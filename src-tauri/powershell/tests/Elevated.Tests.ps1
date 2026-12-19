BeforeAll {
    . "$PSScriptRoot\Fixtures.ps1"
    $windows = "$TestDrive\windows"
    $config = (New-Item -ItemType Directory -Force "$windows\Windows\System32\config").FullName
    [ImageFixture]::CreateSoftwareHive("$config\SOFTWARE", '19045')
    $temporary = (New-Item -ItemType Directory -Force "$TestDrive\temporary").FullName
    $wimFolder = "$TestDrive\wim"
    $esdFolder = "$TestDrive\esd"
    [ImageFixture]::Capture((Join-Path (New-MediaFolder $wimFolder) 'install.wim'), $windows, $temporary, $false)
    [ImageFixture]::Capture((Join-Path (New-MediaFolder $esdFolder) 'install.esd'), $windows, $temporary, $true)
}

Describe 'Reading the installed build as administrator' {
    It 'reads it from a WIM inside an ISO, then detaches it and leaves no files behind' {
        $iso = "$TestDrive\wim.iso"
        New-Iso $wimFolder $iso
        $before = @(Get-ChildItem ([IO.Path]::GetTempPath()) -Filter 'tiny1x-*').Count
        (Invoke-ImageService '-Operation', 'ReadInstalledBuild', '-Path', $iso, '-Index', '1').ok | Should -Be 19045
        Test-Attached $iso | Should -BeFalse
        @(Get-ChildItem ([IO.Path]::GetTempPath()) -Filter 'tiny1x-*').Count | Should -Be $before
    }

    It 'reads it from a solid ESD' {
        (Invoke-ImageService '-Operation', 'ReadInstalledBuild', '-Path', $esdFolder, '-Index', '1').ok | Should -Be 19045
    }

    It 'reports an edition that does not exist' {
        (Invoke-ImageService '-Operation', 'ReadInstalledBuild', '-Path', $wimFolder, '-Index', '9').error.kind | Should -Be 'failed'
    }
}
