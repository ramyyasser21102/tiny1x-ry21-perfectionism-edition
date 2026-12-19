param([switch]$Elevated)

$ErrorActionPreference = 'Stop'
$pester = Get-Module -ListAvailable Pester | Where-Object { $_.Version.Major -ge 5 } | Sort-Object Version -Descending | Select-Object -First 1
if (-not $pester) { throw 'Pester 5 or newer is needed: Install-Module Pester -Scope CurrentUser' }
$suite = if ($Elevated) { 'Elevated' } else { 'Standard' }
$command = "`$ErrorActionPreference = 'Stop'; Import-Module '$($pester.Path)'; `$run = Invoke-Pester -Path '$PSScriptRoot\tests\$suite.Tests.ps1' -Output Detailed -PassThru; if (`$run.Result -ne 'Passed') { exit 1 }"
$env:PSModulePath = $null
& "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -Command $command
exit $LASTEXITCODE
