param(
    [Parameter(Mandatory)][string]$PreviousInstaller,
    [Parameter(Mandatory)][string]$CurrentInstaller
)

$ErrorActionPreference = 'Stop'
$legacy = Join-Path $env:LOCALAPPDATA 'com.notehelena.desktop'
$current = Join-Path $env:LOCALAPPDATA 'NoteHelena/data'
$testRoot = Join-Path $env:TEMP "NoteHelena-installer-test-$([guid]::NewGuid())"
$install = Join-Path $testRoot 'installed'
$program = Join-Path $install 'notehelena.exe'
$uninstaller = Join-Path $install 'uninstall.exe'
$fixture = Join-Path $PSScriptRoot 'windows-profile-fixture.mjs'

foreach ($root in @($legacy, $current)) {
    if (Test-Path -LiteralPath $root) {
        throw "Run this check on a fresh disposable Windows user. A NoteHelena data location already exists."
    }
}

function Install-App([string]$Package) {
    $process = Start-Process -FilePath $Package -ArgumentList '/S', "/D=$install" -Wait -PassThru
    if ($process.ExitCode -ne 0 -or !(Test-Path -LiteralPath $program)) {
        throw "The installer did not finish successfully. Exit code $($process.ExitCode)."
    }
}

function Uninstall-App {
    $process = Start-Process -FilePath $uninstaller -ArgumentList '/S', '/DELETEAPPDATA' -Wait -PassThru
    if ($process.ExitCode -ne 0 -or (Test-Path -LiteralPath $program)) {
        throw "The uninstaller did not remove the executable. Exit code $($process.ExitCode)."
    }
}

function Start-And-Close-App([string]$DataRoot) {
    $process = Start-Process -FilePath $program -PassThru
    try {
        $deadline = (Get-Date).AddSeconds(45)
        do {
            Start-Sleep -Milliseconds 250
            $process.Refresh()
            if ($process.HasExited) { throw "NoteHelena exited during startup with code $($process.ExitCode)." }
        } until (($process.MainWindowHandle -ne 0 -and $process.MainWindowTitle -match '^Dashboard') -or (Get-Date) -ge $deadline)
        if ($process.MainWindowTitle -notmatch '^Dashboard') {
            throw 'The dashboard title did not load in the Windows WebView.'
        }
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(30000) -or $process.ExitCode -ne 0) {
            throw 'NoteHelena did not close cleanly.'
        }
    } finally {
        if (!$process.HasExited) { Stop-Process -Id $process.Id -Force }
    }
    $pointer = Get-Content -LiteralPath (Join-Path $DataRoot 'active-profile') -Raw
    $id = [guid]($pointer.Trim())
    $database = Join-Path $DataRoot "profiles/$id/notehelena.sqlite3"
    if (!(Test-Path -LiteralPath $database)) { throw 'The active SQLite profile is missing.' }
    return $database
}

Install-App $PreviousInstaller
$oldDatabase = Start-And-Close-App $legacy
node $fixture seed $oldDatabase 5
if ($LASTEXITCODE) { throw 'Could not seed the Phase 8 profile.' }

Install-App $CurrentInstaller
if ((Get-Item -LiteralPath $program).VersionInfo.ProductVersion -notmatch '^0\.1\.1') {
    throw 'The upgrade did not install the expected executable version.'
}
if ((Start-And-Close-App $legacy) -ne $oldDatabase -or (Test-Path -LiteralPath $current)) {
    throw 'The upgrade selected a different data location.'
}
Uninstall-App
node $fixture check $oldDatabase
if ($LASTEXITCODE) { throw 'The upgrade or uninstallation did not preserve the legacy record.' }

# Move only data created by this test to exercise a second clean installation.
Move-Item -LiteralPath $legacy -Destination (Join-Path $testRoot 'retained-phase-8-profile')
Install-App $CurrentInstaller
$newDatabase = Start-And-Close-App $current
node $fixture seed $newDatabase
if ($LASTEXITCODE) { throw 'Could not seed the clean profile.' }
Uninstall-App
Install-App $CurrentInstaller
if ((Start-And-Close-App $current) -ne $newDatabase) { throw 'Reinstallation selected a different profile.' }
node $fixture check $newDatabase
if ($LASTEXITCODE) { throw 'The reinstall did not preserve the clean-install record.' }

Write-Host 'Windows clean installation, upgrade, WebView launch, shutdown, restart, and data retention passed.'
