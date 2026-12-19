BeforeAll {
    . "$PSScriptRoot\Fixtures.ps1"
    $wimFolder = "$TestDrive\it's a folder"
    New-MetadataImage (Join-Path (New-MediaFolder $wimFolder) 'install.wim')
    $esdFolder = "$TestDrive\esd"
    New-MetadataImage (Join-Path (New-MediaFolder $esdFolder) 'install.esd')
    $iso = "$TestDrive\windows 7 [misleading].iso"
    New-Iso $wimFolder $iso
}

Describe 'Reading editions' {
    It 'reports the facts of every edition in an extracted folder' {
        $editions = (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $wimFolder).ok
        $editions.Count | Should -Be 2
        $editions[1].index | Should -Be 6
        $editions[1].name | Should -Be 'Windows 10 Pro'
        $editions[1].editionId | Should -Be 'Professional'
        $editions[1].installationType | Should -Be 'Client'
        $editions[1].architecture | Should -Be 9
        $editions[1].build | Should -Be 19041
        $editions[1].revision | Should -Be 2965
        $editions[1].language | Should -Be 'en-GB'
    }

    It 'reads an ESD image' {
        (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $esdFolder).ok.Count | Should -Be 2
    }

    It 'reads an ISO, then detaches it and leaves it unchanged' {
        $before = (Get-FileHash $iso).Hash
        (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $iso).ok[0].build | Should -Be 19041
        Test-Attached $iso | Should -BeFalse
        (Get-FileHash $iso).Hash | Should -Be $before
    }

    It 'uses the existing drive of an ISO that was already attached' {
        Mount-DiskImage -ImagePath $iso -Access ReadOnly | Out-Null
        $drivesBefore = (Get-FixtureDrive).Count
        try {
            (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $iso).ok.Count | Should -Be 2
            Test-Attached $iso | Should -BeTrue
            (Get-FixtureDrive).Count | Should -Be $drivesBefore
        } finally {
            Dismount-DiskImage -ImagePath $iso | Out-Null
        }
    }
}

Describe 'Refusing other files' {
    It 'recognizes a folder without an installation image' {
        (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', "$TestDrive").error.kind | Should -Be 'notInstallationMedia'
    }

    It 'recognizes a file that is not an ISO' {
        $notIso = "$TestDrive\notes.iso"
        Set-Content $notIso 'not an iso'
        (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $notIso).error.kind | Should -Be 'notInstallationMedia'
    }

    It 'recognizes a damaged image and still detaches its ISO' {
        $damagedFolder = "$TestDrive\damaged"
        Set-Content (Join-Path (New-MediaFolder $damagedFolder) 'install.wim') 'not an image'
        $damagedIso = "$TestDrive\damaged.iso"
        New-Iso $damagedFolder $damagedIso
        (Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $damagedIso).error.kind | Should -Be 'notInstallationMedia'
        Test-Attached $damagedIso | Should -BeFalse
    }

    It 'does not call a locked ISO damaged' {
        $lock = [IO.File]::Open($iso, 'Open', 'ReadWrite', 'None')
        try {
            $result = Invoke-ImageService '-Operation', 'ReadEditions', '-Path', $iso
        } finally {
            $lock.Dispose()
        }
        $result.error.kind | Should -Be 'failed'
        $result.error.message | Should -Not -BeNullOrEmpty
    }

    It 'explains a missing file' {
        $result = Invoke-ImageService '-Operation', 'ReadEditions', '-Path', "$TestDrive\missing.iso"
        $result.error.kind | Should -Be 'failed'
        $result.error.message | Should -Not -BeNullOrEmpty
    }
}

Describe 'Reading the installed build' {
    It 'asks for administrator rights before attaching anything' {
        (Invoke-ImageService '-Operation', 'ReadInstalledBuild', '-Path', $iso, '-Index', '6').error.kind | Should -Be 'needsAdministrator'
        Test-Attached $iso | Should -BeFalse
    }
}

Describe 'Building an ISO' {
    BeforeAll {
        $source = "$TestDrive\build source"
        New-MetadataImage (Join-Path (New-MediaFolder $source) 'install.wim')
        Set-Content "$source\sources\boot.wim" 'boot image'
        Set-Content "$source\setup.exe" 'setup'
        (Get-Item "$source\setup.exe").Attributes = 'Hidden, ReadOnly'
        New-Item -ItemType Directory -Force "$source\boot", "$source\efi\microsoft\boot" | Out-Null
        [IO.File]::WriteAllBytes("$source\boot\etfsboot.com", (New-Object byte[] 4096))
        [IO.File]::WriteAllBytes("$source\efi\microsoft\boot\efisys.bin", (New-Object byte[] 1474560))
        $sourceIso = "$TestDrive\build source.iso"
        New-Iso $source $sourceIso
        $logs = (New-Item -ItemType Directory "$TestDrive\build logs").FullName
        $facts = (Invoke-ImageService '-Operation', 'ReadBuildFacts', '-Path', $source, '-Destination', $logs).ok
        $isoTool = ($facts.tools | Where-Object name -EQ 'oscdimg').path
    }

    It 'reports the time, free space, sizes and signed tools' {
        $facts.startedAt | Should -Match '^\d{4}-\d\d-\d\d \d\d-\d\d-\d\d$'
        $facts.freeBytes | Should -BeGreaterThan 0
        $facts.installationImageBytes | Should -Be (Get-Item "$source\sources\install.wim").Length
        $facts.mediaBytes | Should -Be ((Get-ChildItem $source -Recurse -File -Force | Where-Object Name -NE 'install.wim' | Measure-Object Length -Sum).Sum)
        $facts.isSolid | Should -BeFalse
        $facts.tools.name | Should -Be 'oscdimg', 'DISM'
        foreach ($tool in $facts.tools) {
            Test-Path $tool.path | Should -BeTrue
            $tool.signature | Should -Be 'Valid'
            $tool.signer | Should -Match 'O=Microsoft Corporation'
            $tool.version.Count | Should -Be 4
        }
    }

    It 'reads the free space of a network folder' {
        $networkFolder = "\\localhost\$($logs -replace '^(\w):', '$1$')"
        (Invoke-ImageService '-Operation', 'ReadBuildFacts', '-Path', $source, '-Destination', $networkFolder).ok.freeBytes | Should -BeGreaterThan 0
    }

    It 'leaves out the folders Windows keeps at the root of a drive' {
        $drive = "$TestDrive\installer drive"
        New-MetadataImage (Join-Path (New-MediaFolder $drive) 'install.wim')
        foreach ($name in 'System Volume Information', '$RECYCLE.BIN') {
            New-Item -ItemType Directory "$drive\$name" | Out-Null
            Set-Content -LiteralPath "$drive\$name\private.txt" 'private'
        }
        (Invoke-ImageService '-Operation', 'ReadBuildFacts', '-Path', $drive, '-Destination', $logs).ok.mediaBytes | Should -Be 0
        $media = "$TestDrive\copied drive"
        (Invoke-ImageService '-Operation', 'CopyMedia', '-Path', $drive, '-Destination', $media, '-LogFolder', $logs).PSObject.Properties.Name | Should -Be 'ok'
        (Get-ChildItem $media -Force).Name | Should -Be 'sources'
    }

    It 'recognizes a solid image' {
        (Invoke-ImageService '-Operation', 'ReadBuildFacts', '-Path', $esdFolder, '-Destination', $logs).ok.isSolid | Should -BeTrue
    }

    It 'copies an ISO without its installation image into writable files and folders, then detaches it' {
        $before = (Get-FileHash $sourceIso).Hash
        $media = "$TestDrive\copied media"
        $result = Invoke-ImageService '-Operation', 'CopyMedia', '-Path', $sourceIso, '-Destination', $media, '-LogFolder', $logs
        $result.PSObject.Properties.Name | Should -Be 'ok'
        Get-Content "$media\sources\boot.wim" | Should -Be 'boot image'
        Test-Path "$media\sources\install.wim" | Should -BeFalse
        @(Get-ChildItem $media -Recurse -Force | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReadOnly }).Count | Should -Be 0
        Test-Path "$logs\copy.log" | Should -BeTrue
        Test-Attached $sourceIso | Should -BeFalse
        (Get-FileHash $sourceIso).Hash | Should -Be $before
    }

    It 'keeps hidden files and leaves the source folder unchanged' {
        $media = "$TestDrive\copied folder"
        Invoke-ImageService '-Operation', 'CopyMedia', '-Path', $source, '-Destination', $media, '-LogFolder', $logs | Out-Null
        Get-Content "$media\setup.exe" -Force | Should -Be 'setup'
        (Get-Item "$source\setup.exe" -Force).IsReadOnly | Should -BeTrue
        Test-Path "$source\sources\install.wim" | Should -BeTrue
    }

    It 'creates an ISO that keeps every file and has <expected>' -TestCases @(
        @{ expected = 'BIOS and UEFI boot entries'; bios = @('-HasBiosBoot'); platforms = @(0, 0xEF) }
        @{ expected = 'only a UEFI boot entry'; bios = @(); platforms = @(0xEF) }
    ) {
        param($bios, $platforms)
        $iso = "$TestDrive\created $($platforms.Count).iso"
        $result = Invoke-ImageService (@('-Operation', 'CreateIso', '-Path', $source, '-Destination', $iso, '-Tool', $isoTool, '-LogFolder', $logs) + $bios)
        $result.PSObject.Properties.Name | Should -Be 'ok'
        Get-BootPlatform $iso | Should -Be $platforms
        $drive = (Mount-DiskImage -ImagePath $iso -Access ReadOnly -PassThru | Get-Volume).DriveLetter
        try {
            [IO.File]::ReadAllText("${drive}:\setup.exe").Trim() | Should -Be 'setup'
        } finally {
            Dismount-DiskImage -ImagePath $iso | Out-Null
        }
        Test-Path "$logs\iso.log" | Should -BeTrue
    }

    It 'explains missing boot files' {
        $result = Invoke-ImageService '-Operation', 'CreateIso', '-Path', $wimFolder, '-Destination', "$TestDrive\unbootable.iso", '-Tool', $isoTool, '-LogFolder', $logs, '-HasBiosBoot'
        $result.error.message | Should -Match 'etfsboot\.com'
    }

    It 'reports an ISO tool that fails' {
        $result = Invoke-ImageService '-Operation', 'CreateIso', '-Path', $source, '-Destination', "$TestDrive\no folder\new.iso", '-Tool', $isoTool, '-LogFolder', $logs
        $result.error.message | Should -Match 'exit code'
    }

    It 'moves a finished ISO into place with its checksum' {
        $unfinished = "$TestDrive\unfinished.iso"
        [IO.File]::WriteAllText($unfinished, 'abc')
        $finished = (Invoke-ImageService '-Operation', 'FinishIso', '-Path', $unfinished, '-Destination', "$TestDrive\finished.iso").ok
        $finished.sha256 | Should -BeExactly 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad'
        $finished.bytes | Should -Be 3
        Test-Path $unfinished | Should -BeFalse
        Test-Path "$TestDrive\finished.iso" | Should -BeTrue
    }

    It 'never overwrites an ISO that appeared during the build' {
        Set-Content "$TestDrive\new.iso" 'new'
        Set-Content "$TestDrive\existing.iso" 'a good build'
        $result = Invoke-ImageService '-Operation', 'FinishIso', '-Path', "$TestDrive\new.iso", '-Destination', "$TestDrive\existing.iso"
        $result.error.kind | Should -Be 'failed'
        Get-Content "$TestDrive\existing.iso" | Should -Be 'a good build'
    }
}
