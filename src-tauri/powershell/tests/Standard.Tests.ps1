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
