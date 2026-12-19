param(
    [Parameter(Mandatory)][ValidateSet('ReadEditions', 'ReadInstalledBuild', 'ReadBuildFacts', 'CopyMedia', 'ExportEdition', 'CreateIso', 'FinishIso')][string]$Operation,
    [Parameter(Mandatory)][string]$Path,
    [uint32]$Index,
    [string]$Destination,
    [string]$LogFolder,
    [string]$Tool,
    [switch]$HasBiosBoot
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$env:PSModulePath = [Environment]::GetEnvironmentVariable('PSModulePath', 'Machine')
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false

$corruptFileErrorId = 'HRESULT 0x80070570*'
$largestMetadata = 16MB
$driveRootFolders = 'System Volume Information', '$RECYCLE.BIN'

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
        if ($_.FullyQualifiedErrorId -like $corruptFileErrorId) { throw (New-Object IO.InvalidDataException $_.Exception.Message) }
        throw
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
    param([string]$Image, [uint32]$Index)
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
        [InstalledWindows]::ExtractFile($Image, $Index, '\Windows\System32\config\SOFTWARE', $hive, $workFolder)
        [uint32][InstalledWindows]::ReadText($hive, 'Microsoft\Windows NT\CurrentVersion', 'CurrentBuild')
    } finally {
        Remove-Item -LiteralPath $workFolder -Recurse -Force
    }
}

function Read-BuildFacts {
    param([string]$Image, [string]$OutputFolder)
    $installationImage = Get-Item -LiteralPath $Image -Force
    $mediaRoot = $installationImage.Directory.Parent.FullName
    $allFiles = Get-ChildItem -LiteralPath $mediaRoot -Force |
        Where-Object { $_.Name -notin $driveRootFolders } |
        Get-ChildItem -Recurse -File -Force |
        Measure-Object -Property Length -Sum
    [ordered]@{
        startedAt = Get-Date -Format 'yyyy-MM-dd HH-mm-ss'
        freeBytes = Read-FreeSpace $OutputFolder
        mediaBytes = [long]$allFiles.Sum - $installationImage.Length
        installationImageBytes = $installationImage.Length
        isSolid = $installationImage.Extension -eq '.esd'
        tools = @(
            Read-Tool 'oscdimg' (Find-IsoTool)
            Read-Tool 'DISM' "$env:SystemRoot\System32\dismapi.dll"
        )
    }
}

function Read-FreeSpace {
    param([string]$Folder)
    Add-Type -TypeDefinition @'
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class Disk {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool GetDiskFreeSpaceEx(string folder, out ulong available, out ulong total, out ulong free);

    public static ulong ReadFreeSpace(string folder) {
        ulong available, total, free;
        if (!GetDiskFreeSpaceEx(folder, out available, out total, out free)) throw new Win32Exception(Marshal.GetLastWin32Error());
        return available;
    }
}
'@
    [Disk]::ReadFreeSpace($Folder)
}

function Find-IsoTool {
    $registry = [Microsoft.Win32.RegistryKey]::OpenBaseKey('LocalMachine', 'Registry32')
    try {
        $roots = $registry.OpenSubKey('SOFTWARE\Microsoft\Windows Kits\Installed Roots')
        if (-not $roots) { return }
        try {
            $kit = $roots.GetValue('KitsRoot10')
        } finally {
            $roots.Dispose()
        }
    } finally {
        $registry.Dispose()
    }
    if (-not $kit) { return }
    [IO.Path]::Combine($kit, 'Assessment and Deployment Kit\Deployment Tools', $env:PROCESSOR_ARCHITECTURE, 'Oscdimg\oscdimg.exe')
}

function Read-Tool {
    param([string]$Name, [string]$File)
    $facts = [ordered]@{ name = $Name; path = $null; version = @(0, 0, 0, 0); signature = ''; signer = '' }
    if ([IO.File]::Exists($File)) {
        $version = [Diagnostics.FileVersionInfo]::GetVersionInfo($File)
        $signature = Get-AuthenticodeSignature -LiteralPath $File
        $facts.path = $File
        $facts.version = @($version.FileMajorPart, $version.FileMinorPart, $version.FileBuildPart, $version.FilePrivatePart)
        $facts.signature = "$($signature.Status)"
        if ($signature.SignerCertificate) { $facts.signer = $signature.SignerCertificate.Subject }
    }
    $facts
}

function Copy-Media {
    param([string]$Image, [string]$Media, [string]$Logs)
    $mediaRoot = [IO.Path]::GetDirectoryName([IO.Path]::GetDirectoryName($Image))
    $excludedFolders = $driveRootFolders | ForEach-Object { [IO.Path]::Combine($mediaRoot, $_) }
    & "$env:SystemRoot\System32\robocopy.exe" $mediaRoot $Media /E /COPY:DAT /DCOPY:DAT /A-:R /XJ /XF $Image /XD $excludedFolders /R:2 /W:2 /NP "/UNILOG:$Logs\copy.log" | Out-Null
    if ([IO.Directory]::Exists($Media)) {
        @(Get-Item -LiteralPath $Media -Force) + @(Get-ChildItem -LiteralPath $Media -Recurse -Directory -Force) |
            ForEach-Object { $_.Attributes = $_.Attributes -band -bnot [IO.FileAttributes]::ReadOnly }
    }
    if ($LASTEXITCODE -ge 8) { throw "Copying the installation files failed with exit code $LASTEXITCODE. See copy.log." }
}

function Export-Edition {
    param([string]$Image, [uint32]$Index, [string]$Media, [string]$Logs)
    $export = @{
        SourceImagePath = $Image
        SourceIndex = $Index
        DestinationImagePath = "$Media\sources\install.wim"
        CompressionType = 'Max'
        CheckIntegrity = $true
        ScratchDirectory = [IO.Path]::GetDirectoryName($Media)
        LogPath = "$Logs\export.log"
    }
    Export-WindowsImage @export | Out-Null
}

function New-BootableIso {
    param([string]$Media, [string]$Iso, [string]$IsoTool, [bool]$HasBiosBoot, [string]$Logs)
    $entries = @(if ($HasBiosBoot) { 'p0,e,bboot\etfsboot.com' }) + 'pEF,e,befi\microsoft\boot\efisys.bin'
    foreach ($bootFile in $entries -replace '^\w+,e,b') {
        if (-not [IO.File]::Exists("$Media\$bootFile")) { throw "The installation files have no $bootFile." }
    }
    $arguments = '-m', '-o', '-h', '-u2', '-udfver102', '-lTINY1X', "-bootdata:$($entries.Count)#$($entries -join '#')", '.', $Iso
    $ErrorActionPreference = 'Continue'
    Push-Location -LiteralPath $Media
    try {
        & $IsoTool $arguments 2>&1 | ForEach-Object { "$_" } | Set-Content -LiteralPath "$Logs\iso.log" -Encoding UTF8
    } finally {
        Pop-Location
    }
    if ($LASTEXITCODE -ne 0) { throw "oscdimg failed with exit code $LASTEXITCODE. See iso.log." }
}

function Complete-Iso {
    param([string]$Iso, [string]$Output)
    $finished = [ordered]@{
        sha256 = (Get-FileHash -LiteralPath $Iso -Algorithm SHA256).Hash.ToLowerInvariant()
        bytes = (Get-Item -LiteralPath $Iso).Length
    }
    [IO.File]::Move($Iso, $Output)
    $finished
}

function ConvertTo-Failure {
    param([Exception]$Exception)
    if ($Exception -is [IO.InvalidDataException]) { return @{ kind = 'notInstallationMedia' } }
    if ($Exception -is [Security.SecurityException]) { return @{ kind = 'needsAdministrator' } }
    @{ kind = 'failed'; message = $Exception.GetBaseException().Message }
}

try {
    $result = switch ($Operation) {
        'ReadEditions' { Invoke-WithInstallationImage $Path { param($image) Read-Editions $image } }
        'ReadInstalledBuild' { Assert-Administrator; Invoke-WithInstallationImage $Path { param($image) Read-InstalledBuild $image $Index } }
        'ReadBuildFacts' { Invoke-WithInstallationImage $Path { param($image) Read-BuildFacts $image $Destination } }
        'CopyMedia' { Invoke-WithInstallationImage $Path { param($image) Copy-Media $image $Destination $LogFolder } }
        'ExportEdition' { Assert-Administrator; Invoke-WithInstallationImage $Path { param($image) Export-Edition $image $Index $Destination $LogFolder } }
        'CreateIso' { New-BootableIso $Path $Destination $Tool $HasBiosBoot $LogFolder }
        'FinishIso' { Complete-Iso $Path $Destination }
    }
    if ($Operation -eq 'ReadEditions') { $result = @($result) }
    $hasAnswer = $null -ne $result
    ConvertTo-Json -InputObject @{ ok = if ($hasAnswer) { , $result } else { $null } } -Depth 4 -Compress
} catch {
    ConvertTo-Json -InputObject @{ error = ConvertTo-Failure $_.Exception } -Compress
}
