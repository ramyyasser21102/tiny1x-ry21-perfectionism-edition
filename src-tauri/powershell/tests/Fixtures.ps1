$script:imageService = Join-Path (Split-Path $PSScriptRoot) 'ImageService.ps1'

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using ComStream = System.Runtime.InteropServices.ComTypes.IStream;

public static class ImageFixture {
    [DllImport("wimgapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr WIMCreateFile(string path, uint access, uint disposition, uint flags, uint compression, out uint result);
    [DllImport("wimgapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool WIMSetTemporaryPath(IntPtr handle, string path);
    [DllImport("wimgapi.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr WIMCaptureImage(IntPtr handle, string path, uint flags);
    [DllImport("wimgapi.dll")]
    static extern bool WIMCloseHandle(IntPtr handle);
    [DllImport("offreg.dll")]
    static extern int ORCreateHive(out IntPtr hive);
    [DllImport("offreg.dll", CharSet = CharSet.Unicode)]
    static extern int ORCreateKey(IntPtr parent, string name, string className, uint options, IntPtr security, out IntPtr key, out uint disposition);
    [DllImport("offreg.dll", CharSet = CharSet.Unicode)]
    static extern int ORSetValue(IntPtr key, string name, uint type, byte[] data, uint size);
    [DllImport("offreg.dll", CharSet = CharSet.Unicode)]
    static extern int ORSaveHive(IntPtr hive, string path, uint major, uint minor);
    [DllImport("offreg.dll")]
    static extern int ORCloseKey(IntPtr key);
    [DllImport("offreg.dll")]
    static extern int ORCloseHive(IntPtr hive);

    static void Require(bool succeeded) {
        if (!succeeded) throw new Win32Exception(Marshal.GetLastWin32Error());
    }

    static void Require(int error) {
        if (error != 0) throw new Win32Exception(error);
    }

    public static void SaveStream(object source, string path) {
        var stream = (ComStream)source;
        var buffer = new byte[1 << 16];
        var read = Marshal.AllocHGlobal(4);
        try {
            using (var file = File.Create(path)) {
                while (true) {
                    stream.Read(buffer, buffer.Length, read);
                    var count = Marshal.ReadInt32(read);
                    if (count == 0) break;
                    file.Write(buffer, 0, count);
                }
            }
        } finally {
            Marshal.FreeHGlobal(read);
        }
    }

    public static void CreateSoftwareHive(string path, string build) {
        IntPtr hive;
        Require(ORCreateHive(out hive));
        try {
            var key = hive;
            foreach (var name in new[] { "Microsoft", "Windows NT", "CurrentVersion" }) {
                IntPtr child;
                uint disposition;
                Require(ORCreateKey(key, name, null, 0, IntPtr.Zero, out child, out disposition));
                if (key != hive) ORCloseKey(key);
                key = child;
            }
            var data = Encoding.Unicode.GetBytes(build + "\0");
            Require(ORSetValue(key, "CurrentBuild", 1, data, (uint)data.Length));
            ORCloseKey(key);
            Require(ORSaveHive(hive, path, 10, 0));
        } finally {
            ORCloseHive(hive);
        }
    }

    public static void Capture(string image, string folder, string temporary, bool solid) {
        uint result;
        var handle = WIMCreateFile(image, 0x40000000, 4, solid ? 0x20000000u : 0u, solid ? 3u : 1u, out result);
        Require(handle != IntPtr.Zero);
        try {
            Require(WIMSetTemporaryPath(handle, temporary));
            var captured = WIMCaptureImage(handle, folder, 0);
            Require(captured != IntPtr.Zero);
            WIMCloseHandle(captured);
        } finally {
            WIMCloseHandle(handle);
        }
    }
}
'@

function Invoke-ImageService {
    param([string[]]$Arguments)
    $output = & "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $script:imageService @Arguments
    $output | Out-String | ConvertFrom-Json
}

function New-MetadataImage {
    param([string]$Path)
    $xml = '<WIM><TOTALBYTES>1</TOTALBYTES>' +
        '<IMAGE INDEX="1"><NAME>Windows 10 Home</NAME><WINDOWS><ARCH>9</ARCH><EDITIONID>Core</EDITIONID><INSTALLATIONTYPE>Client</INSTALLATIONTYPE>' +
        '<LANGUAGES><LANGUAGE>en-GB</LANGUAGE><DEFAULT>en-GB</DEFAULT></LANGUAGES><VERSION><MAJOR>10</MAJOR><MINOR>0</MINOR><BUILD>19041</BUILD><SPBUILD>2965</SPBUILD></VERSION></WINDOWS></IMAGE>' +
        '<IMAGE INDEX="6"><NAME>Windows 10 Pro</NAME><WINDOWS><ARCH>9</ARCH><EDITIONID>Professional</EDITIONID><INSTALLATIONTYPE>Client</INSTALLATIONTYPE>' +
        '<LANGUAGES><LANGUAGE>en-GB</LANGUAGE><DEFAULT>en-GB</DEFAULT></LANGUAGES><VERSION><MAJOR>10</MAJOR><MINOR>0</MINOR><BUILD>19041</BUILD><SPBUILD>2965</SPBUILD></VERSION></WINDOWS></IMAGE></WIM>'
    $metadata = [byte[]](0xFF, 0xFE) + [Text.Encoding]::Unicode.GetBytes($xml)
    $header = New-Object byte[] 208
    [Text.Encoding]::ASCII.GetBytes('MSWIM').CopyTo($header, 0)
    [BitConverter]::GetBytes([int]208).CopyTo($header, 8)
    [BitConverter]::GetBytes([long]$metadata.Length).CopyTo($header, 0x48)
    [BitConverter]::GetBytes([long]208).CopyTo($header, 0x50)
    [BitConverter]::GetBytes([long]$metadata.Length).CopyTo($header, 0x58)
    [IO.File]::WriteAllBytes($Path, [byte[]]($header + $metadata))
}

function New-MediaFolder {
    param([string]$Path)
    (New-Item -ItemType Directory -Force (Join-Path $Path 'sources')).FullName
}

function New-Iso {
    param([string]$Folder, [string]$Path)
    $image = New-Object -ComObject IMAPI2FS.MsftFileSystemImage
    $image.FileSystemsToCreate = 4
    $image.VolumeName = 'FIXTURE'
    $image.Root.AddTree($Folder, $false)
    [ImageFixture]::SaveStream($image.CreateResultImage().ImageStream, $Path)
}

function Get-FixtureDrive {
    , @(Get-Volume | Where-Object { $_.DriveType -eq 'CD-ROM' -and $_.FileSystemLabel -eq 'FIXTURE' })
}

function Test-Attached {
    param([string]$Path)
    (Get-DiskImage -ImagePath $Path).Attached
}

function Get-BootPlatform {
    param([string]$Iso)
    $stream = [IO.File]::OpenRead($Iso)
    try {
        $reader = New-Object IO.BinaryReader $stream
        $stream.Position = 17 * 2048 + 0x47
        $stream.Position = [long]$reader.ReadUInt32() * 2048
        $catalog = $reader.ReadBytes(2048)
        $catalog[1]
        for ($entry = 64; $catalog[$entry] -in 0x90, 0x91; $entry += 64) { $catalog[$entry + 1] }
    } finally {
        $stream.Dispose()
    }
}
