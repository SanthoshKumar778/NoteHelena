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

function Find-VerifiedAutomaticBackup([string]$DataRoot) {
    $catalog = Join-Path $DataRoot 'backups/catalog.json'
    if (!(Test-Path -LiteralPath $catalog -PathType Leaf)) { return }
    $receipts = Get-Content -LiteralPath $catalog -Raw | ConvertFrom-Json -AsHashtable
    foreach ($entry in $receipts.Values) {
        if ($entry.kind -eq 'automatic' -and $null -ne $entry.verified -and
            (Test-Path -LiteralPath $entry.path -PathType Leaf) -and
            (Get-Item -LiteralPath $entry.path).Length -eq $entry.verified.bytes) {
            return $entry.path
        }
    }
}

function Start-And-Close-App([string]$DataRoot, [switch]$WaitForBackup) {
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
        if ($WaitForBackup) {
            $deadline = (Get-Date).AddSeconds(45)
            while (!(Find-VerifiedAutomaticBackup $DataRoot)) {
                if ($process.HasExited -or (Get-Date) -ge $deadline) {
                    throw 'The installed app did not create a verified automatic backup.'
                }
                Start-Sleep -Milliseconds 250
            }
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

function New-RetentionFixture([string]$DataRoot, [string]$Database) {
    $attachment = Join-Path (Split-Path -Parent $Database) "attachments/$([guid]::NewGuid())"
    [System.IO.File]::WriteAllBytes($attachment, [byte[]](0, 1, 27, 137, 255))
    $backup = Find-VerifiedAutomaticBackup $DataRoot
    if (!$backup) { throw 'A verified managed backup is required for the retention test.' }
    return @{
        Attachment = $attachment
        AttachmentHash = (Get-FileHash -LiteralPath $attachment -Algorithm SHA256).Hash
        Backup = $backup
        BackupHash = (Get-FileHash -LiteralPath $backup -Algorithm SHA256).Hash
    }
}

function Assert-RetentionFixture($Fixture) {
    if ((Get-FileHash -LiteralPath $Fixture.Attachment -Algorithm SHA256).Hash -ne $Fixture.AttachmentHash) {
        throw 'The original attachment bytes changed.'
    }
    if ((Get-FileHash -LiteralPath $Fixture.Backup -Algorithm SHA256).Hash -ne $Fixture.BackupHash) {
        throw 'The original verified backup bytes changed.'
    }
}

function Find-WebView2Runtime {
    $roots = @(
        ${env:ProgramFiles(x86)}
        $env:ProgramFiles
        $env:LOCALAPPDATA
    ) | Where-Object { $_ } | Sort-Object -Unique
    foreach ($root in $roots) {
        $versions = Join-Path $root 'Microsoft/EdgeWebView/Application'
        if (Test-Path -LiteralPath $versions -PathType Container) {
            foreach ($version in Get-ChildItem -LiteralPath $versions -Directory) {
                $executable = Join-Path $version.FullName 'msedgewebview2.exe'
                if (Test-Path -LiteralPath $executable -PathType Leaf) { $executable }
            }
        }
    }
}

function Test-RestrictedNetworkLaunch([string]$DataRoot, [string]$Database) {
    $webviews = @(Find-WebView2Runtime)
    if (!$webviews.Count) {
        Write-Host 'Restricted-network launch skipped because WebView2 runtime executables could not be identified.'
        return $false
    }
    $ruleNames = @()
    try {
        try {
            $networks = @(Get-NetConnectionProfile)
            if (!$networks.Count) { throw 'No active network profile was identified.' }
            foreach ($network in $networks) {
                $profile = if ($network.NetworkCategory -eq 'DomainAuthenticated') { 'Domain' } else { [string]$network.NetworkCategory }
                if (!(Get-NetFirewallProfile -PolicyStore ActiveStore -Name $profile).Enabled) {
                    throw 'Windows Firewall is not enabled on every active network profile.'
                }
            }
            foreach ($executable in @($program) + $webviews) {
                $name = "NoteHelenaSmoke-$([guid]::NewGuid())"
                $ruleNames += $name
                New-NetFirewallRule -Name $name -DisplayName $name -Direction Outbound -Action Block `
                    -Program $executable -Profile Any -Enabled True | Out-Null
                $activeRule = Get-NetFirewallRule -PolicyStore ActiveStore -Name $name
                if ($activeRule.Enabled -ne 'True' -or $activeRule.Action -ne 'Block') {
                    throw 'A process-scoped outbound block did not appear in the active rules.'
                }
            }
        } catch {
            Write-Host "Restricted-network launch skipped because runner firewall isolation was unavailable. $($_.Exception.Message)"
            return $false
        }
        if ((Start-And-Close-App $DataRoot) -ne $Database) {
            throw 'The restricted-network launch selected a different profile.'
        }
        Write-Host 'Installed app launched and shut down with outbound rules for NoteHelena and WebView2.'
        return $true
    } finally {
        foreach ($name in $ruleNames) {
            Remove-NetFirewallRule -Name $name -ErrorAction SilentlyContinue
        }
    }
}

$preinstalledWebView2 = @(Find-WebView2Runtime)
if ($preinstalledWebView2.Count) {
    $versions = $preinstalledWebView2 | ForEach-Object { (Get-Item -LiteralPath $_).VersionInfo.ProductVersion } | Sort-Object -Unique
    Write-Host "WebView2 Runtime detected before install. Versions: $($versions -join ', ')"
} else {
    Write-Host 'WebView2 Runtime was not found in the standard locations before installation.'
}

Install-App $PreviousInstaller
$oldDatabase = Start-And-Close-App $legacy -WaitForBackup
node $fixture seed $oldDatabase 5
if ($LASTEXITCODE) { throw 'Could not seed the Phase 8 profile.' }
$oldFiles = New-RetentionFixture $legacy $oldDatabase

Install-App $CurrentInstaller
if ((Get-Item -LiteralPath $program).VersionInfo.ProductVersion -notmatch '^0\.1\.1') {
    throw 'The upgrade did not install the expected executable version.'
}
if ((Start-And-Close-App $legacy) -ne $oldDatabase -or (Test-Path -LiteralPath $current)) {
    throw 'The upgrade selected a different data location.'
}
Assert-RetentionFixture $oldFiles
Uninstall-App
node $fixture check $oldDatabase
if ($LASTEXITCODE) { throw 'The upgrade or uninstallation did not preserve the legacy record.' }
Assert-RetentionFixture $oldFiles

# Move only data created by this test to exercise a second clean installation.
Move-Item -LiteralPath $legacy -Destination (Join-Path $testRoot 'retained-phase-8-profile')
Install-App $CurrentInstaller
$newDatabase = Start-And-Close-App $current -WaitForBackup
node $fixture seed $newDatabase
if ($LASTEXITCODE) { throw 'Could not seed the clean profile.' }
$newFiles = New-RetentionFixture $current $newDatabase
Uninstall-App
Assert-RetentionFixture $newFiles
Install-App $CurrentInstaller
if ((Start-And-Close-App $current) -ne $newDatabase) { throw 'Reinstallation selected a different profile.' }
node $fixture check $newDatabase
if ($LASTEXITCODE) { throw 'The reinstall did not preserve the clean-install record.' }
Assert-RetentionFixture $newFiles
$restrictedNetworkPassed = Test-RestrictedNetworkLaunch $current $newDatabase
node $fixture check $newDatabase
if ($LASTEXITCODE) { throw 'The final launch did not preserve the clean-install record.' }
Assert-RetentionFixture $newFiles

if ($env:GITHUB_OUTPUT) {
    ("preinstalled_webview2={0}" -f ($preinstalledWebView2.Count -gt 0)).ToLowerInvariant() >> $env:GITHUB_OUTPUT
    ("restricted_network={0}" -f $restrictedNetworkPassed).ToLowerInvariant() >> $env:GITHUB_OUTPUT
}

Write-Host 'Windows clean installation, upgrade, WebView launch, shutdown, restart, and database, attachment, and backup retention passed.'
