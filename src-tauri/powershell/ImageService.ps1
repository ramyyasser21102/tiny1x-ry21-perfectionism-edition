param(
    [Parameter(Mandatory)][ValidateSet('ReadEditions', 'ReadInstalledBuild', 'RestartAsAdministrator')][string]$Operation,
    [Parameter(Mandatory)][string]$Path,
    [uint32]$Index,
    [string]$Executable
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$env:PSModulePath = [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine')
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false

$corruptImageCodes = @(0x80070570, 0xC03A0005)
$cancelledByUser = 1223
$largestMetadata = 16MB

function Invoke-WithInstallationImage {
    param([string]$Source, [scriptblock]$Action)
    if ([IO.Directory]::Exists($Source)) {
        return & $Action (Find-InstallationImage $Source)
    }
    $diskImage = Get-SourceDiskImage $Source
    $wasAttached = $diskImage.Attached
    try {
        if (-not $wasAttached) { $diskImage = Mount-DiskImage -ImagePath $Source -Access ReadOnly -PassThru }
        $volume = $diskImage | Get-Volume
        if (-not $volume.DriveLetter) { throw 'Windows did not assign a drive letter to the ISO.' }
        & $Action (Find-InstallationImage "$($volume.DriveLetter):\")
    } finally {
        if (-not $wasAttached) { Dismount-DiskImage -ImagePath $Source | Out-Null }
    }
}

function Get-SourceDiskImage {
    param([string]$Source)
    if (-not [IO.File]::Exists($Source)) { throw "The file was not found: $Source" }
    try {
        Get-DiskImage -ImagePath $Source
    } catch [Microsoft.Management.Infrastructure.CimException] {
        throw (New-Object IO.InvalidDataException $_.Exception.Message)
    }
}

function Find-InstallationImage {
    param([string]$Root)
    foreach ($name in 'install.wim', 'install.esd') {
        $candidate = [IO.Path]::Combine($Root, 'sources', $name)
        if ([IO.File]::Exists($candidate)) { return $candidate }
    }
    throw (New-Object IO.InvalidDataException 'No installation image was found.')
}

function Read-Metadata {
    param([string]$Image)
    $stream = [IO.File]::Open($Image, 'Open', 'Read', 'Read')
    try {
        $reader = New-Object IO.BinaryReader $stream
        if ([Text.Encoding]::ASCII.GetString($reader.ReadBytes(5)) -ne 'MSWIM') {
            throw (New-Object IO.InvalidDataException 'The installation image is damaged.')
        }
        $stream.Position = 0x48
        $size = $reader.ReadInt64() -band 0x00FFFFFFFFFFFFFF
        $offset = $reader.ReadInt64()
        if ($size -le 0 -or $size -gt $largestMetadata -or $offset -lt 0 -or $offset -gt $stream.Length - $size) {
            throw (New-Object IO.InvalidDataException 'The installation image is damaged.')
        }
        $stream.Position = $offset
        $document = New-Object Xml.XmlDocument
        $document.XmlResolver = $null
        $document.LoadXml([Text.Encoding]::Unicode.GetString($reader.ReadBytes([int]$size)).TrimStart([char]0xFEFF))
        $document
    } finally {
        $stream.Dispose()
    }
}

function Read-Editions {
    param([string]$Image)
    try {
        $editions = foreach ($edition in (Read-Metadata $Image).SelectNodes('/WIM/IMAGE')) {
            [ordered]@{
                index = [uint32]$edition.GetAttribute('INDEX')
                name = $edition.SelectSingleNode('NAME').InnerText
                editionId = $edition.SelectSingleNode('WINDOWS/EDITIONID').InnerText
                installationType = $edition.SelectSingleNode('WINDOWS/INSTALLATIONTYPE').InnerText
                architecture = [uint32]$edition.SelectSingleNode('WINDOWS/ARCH').InnerText
                build = [uint32]$edition.SelectSingleNode('WINDOWS/VERSION/BUILD').InnerText
                revision = [uint32]$edition.SelectSingleNode('WINDOWS/VERSION/SPBUILD').InnerText
                language = $edition.SelectSingleNode('WINDOWS/LANGUAGES/DEFAULT').InnerText
            }
        }
    } catch [Xml.XmlException], [Management.Automation.PropertyNotFoundException], [Management.Automation.PSInvalidCastException] {
        throw (New-Object IO.InvalidDataException 'The installation image does not describe its editions.')
    }
    , @($editions)
}

function Assert-Administrator {
    $identity = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if (-not $identity.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw (New-Object Security.SecurityException 'Administrator rights are needed.')
    }
}

function Read-InstalledBuild {
    param([string]$Image, [uint32]$Edition)
    Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

public static class InstalledWindows {
    [DllImport("wimgapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr WIMCreateFile(string path, uint access, uint disposition, uint flags, uint compression, out uint result);
    [DllImport("wimgapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool WIMSetTemporaryPath(IntPtr handle, string path);
    [DllImport("wimgapi.dll", SetLastError = true)]
    static extern IntPtr WIMLoadImage(IntPtr handle, uint index);
    [DllImport("wimgapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool WIMExtractImagePath(IntPtr image, string source, string destination, uint flags);
    [DllImport("wimgapi.dll")]
    static extern bool WIMCloseHandle(IntPtr handle);
    [DllImport("offreg.dll", CharSet = CharSet.Unicode)]
    static extern int OROpenHive(string path, out IntPtr hive);
    [DllImport("offreg.dll", CharSet = CharSet.Unicode)]
    static extern int ORGetValue(IntPtr hive, string key, string name, out uint type, byte[] data, ref uint size);
    [DllImport("offreg.dll")]
    static extern int ORCloseHive(IntPtr hive);

    const uint GenericRead = 0x80000000;
    const uint OpenExisting = 3;

    static void Require(bool succeeded) {
        if (!succeeded) throw new Win32Exception(Marshal.GetLastWin32Error());
    }

    static void Require(int error) {
        if (error != 0) throw new Win32Exception(error);
    }

    public static void ExtractFile(string imageFile, uint index, string source, string destination, string temporaryFolder) {
        uint result;
        var file = WIMCreateFile(imageFile, GenericRead, OpenExisting, 0, 0, out result);
        Require(file != IntPtr.Zero);
        try {
            Require(WIMSetTemporaryPath(file, temporaryFolder));
            var image = WIMLoadImage(file, index);
            Require(image != IntPtr.Zero);
            try {
                Require(WIMExtractImagePath(image, source, destination, 0));
            } finally {
                WIMCloseHandle(image);
            }
        } finally {
            WIMCloseHandle(file);
        }
    }

    public static string ReadText(string hiveFile, string key, string name) {
        IntPtr hive;
        Require(OROpenHive(hiveFile, out hive));
        try {
            uint type;
            uint size = 512;
            var data = new byte[size];
            Require(ORGetValue(hive, key, name, out type, data, ref size));
            return Encoding.Unicode.GetString(data, 0, (int)size).TrimEnd('\0');
        } finally {
            ORCloseHive(hive);
        }
    }
}
'@
    $workFolder = Join-Path ([IO.Path]::GetTempPath()) "tiny1x-$([guid]::NewGuid())"
    New-Item -ItemType Directory $workFolder | Out-Null
    try {
        $hive = Join-Path $workFolder 'SOFTWARE'
        [InstalledWindows]::ExtractFile($Image, $Edition, '\Windows\System32\config\SOFTWARE', $hive, $workFolder)
        [uint32][InstalledWindows]::ReadText($hive, 'Microsoft\Windows NT\CurrentVersion', 'CurrentBuild')
    } finally {
        Remove-Item -LiteralPath $workFolder -Recurse -Force
    }
}

function Restart-AsAdministrator {
    param([string]$Program, [string]$Source)
    $argument = '"' + ($Source -replace '(\\+)$', '$1$1') + '"'
    Start-Process -FilePath $Program -ArgumentList $argument -Verb RunAs
}

function Get-Win32Error {
    param([Exception]$Exception)
    for ($current = $Exception; $current; $current = $current.InnerException) {
        if ($current -is [ComponentModel.Win32Exception]) { return $current.NativeErrorCode }
    }
}

function ConvertTo-Failure {
    param([Exception]$Exception)
    $win32Error = Get-Win32Error $Exception
    $isCorrupt = $Exception -is [IO.InvalidDataException] -or
        ($Exception -is [Microsoft.Management.Infrastructure.CimException] -and $corruptImageCodes -contains [uint32]$Exception.StatusCode)
    if ($isCorrupt) { return @{ kind = 'notInstallationMedia' } }
    if ($Exception -is [Security.SecurityException]) { return @{ kind = 'needsAdministrator' } }
    if ($win32Error -eq $cancelledByUser) { return @{ kind = 'administratorRefused' } }
    @{ kind = 'failed'; message = $Exception.GetBaseException().Message }
}

try {
    $result = switch ($Operation) {
        'ReadEditions' { Invoke-WithInstallationImage $Path { param($image) Read-Editions $image } }
        'ReadInstalledBuild' { Assert-Administrator; Invoke-WithInstallationImage $Path { param($image) Read-InstalledBuild $image $Index } }
        'RestartAsAdministrator' { Restart-AsAdministrator $Executable $Path }
    }
    if ($Operation -eq 'ReadEditions') { $result = @($result) }
    ConvertTo-Json -InputObject @{ ok = $result } -Depth 4 -Compress
} catch {
    ConvertTo-Json -InputObject @{ error = ConvertTo-Failure $_.Exception } -Compress
}
