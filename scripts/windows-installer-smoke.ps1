# Contributor/CI acceptance only: never targets an existing Kubo installation.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows') {
    throw 'Run only on a disposable GitHub Actions Windows runner.'
}
$installers = @(Get-ChildItem dist-release/Kubo_*-setup.exe)
if ($installers.Count -ne 1) { throw 'Expected exactly one NSIS preview installer.' }
$id = [guid]::NewGuid().ToString('N')
$installDir = Join-Path $env:RUNNER_TEMP "Kubo prueba Jos$([char]0x00e9) $id"
if (Test-Path $installDir) { throw 'Refusing to reuse an existing installation path.' }
$dataDir = Join-Path $env:APPDATA 'dev.kubo.desktop'
if (Test-Path $dataDir) { throw 'Refusing to test with an existing Kubo data directory.' }
$app = $null
try {
    $installer = Start-Process -FilePath $installers[0].FullName -ArgumentList @('/S', "/D=$installDir") -Wait -PassThru
    if ($installer.ExitCode -ne 0) { throw "NSIS install failed: $($installer.ExitCode)" }
    $binary = Join-Path $installDir 'kubo.exe'
    if (!(Test-Path $binary)) { throw 'Installed executable is missing.' }
    node scripts/windows-smoke.mjs $binary
    if ($LASTEXITCODE -ne 0) { throw 'Installed executable diagnostics failed.' }
    New-Item -ItemType Directory -Path $dataDir -Force | Out-Null
    $sentinel = Join-Path $dataDir "preview-preserve-$id.txt"
    Set-Content -Path $sentinel -Value $id
    $app = Start-Process -FilePath $binary -PassThru
    $deadline = [DateTime]::UtcNow.AddSeconds(30)
    do {
        Start-Sleep -Milliseconds 250
        $app.Refresh()
        if ($app.HasExited) { throw 'Installed app exited before its window opened.' }
    } while ($app.MainWindowHandle -eq 0 -and [DateTime]::UtcNow -lt $deadline)
    if ($app.MainWindowHandle -eq 0 -or $app.MainWindowTitle -ne 'Kubo') { throw 'Kubo window did not open.' }
    $windowTitle = $app.MainWindowTitle
    if (!$app.CloseMainWindow()) { throw 'Could not request normal app close.' }
    if (!$app.WaitForExit(15000)) { throw 'Installed app did not close normally.' }
    $uninstaller = Join-Path $installDir 'uninstall.exe'
    if (!(Test-Path $uninstaller)) { throw 'NSIS uninstaller is missing.' }
    $uninstall = Start-Process -FilePath $uninstaller -ArgumentList '/S' -Wait -PassThru
    if ($uninstall.ExitCode -ne 0) { throw "NSIS uninstall failed: $($uninstall.ExitCode)" }
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    while ((Test-Path $binary) -and [DateTime]::UtcNow -lt $deadline) { Start-Sleep -Milliseconds 250 }
    if (Test-Path $binary) { throw 'Uninstaller did not remove the application.' }
    if (!(Test-Path $sentinel) -or (Get-Content $sentinel).Trim() -ne $id) { throw 'Uninstaller removed or altered persistent data.' }
    @{
        commit = $env:GITHUB_SHA
        install = 'passed'
        unicodePath = 'passed'
        installedDiagnostics = 'passed'
        windowTitle = $windowTitle
        normalClose = 'passed'
        uninstall = 'passed'
        preservedData = 'passed'
        hostOS = 'GitHub Actions Windows Server 2022; Windows 11 acceptance remains pending'
    } | ConvertTo-Json | Set-Content -Encoding utf8 test-results/windows-installer.json
} finally {
    if ($null -ne $app) { $app.Refresh(); if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() } }
    # Only the unique marker created by this test; never remove a data directory.
    if ($sentinel -and (Test-Path $sentinel)) { Remove-Item $sentinel }
}
