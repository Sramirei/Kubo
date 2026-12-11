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
$previousBrowserArguments = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
$debugPort = $null
New-Item -ItemType Directory -Path test-results -Force | Out-Null
$browserLog = Join-Path $PWD 'test-results/windows-webview.log'
if ($env:KUBO_TEST_WEBVIEW_DEBUG -eq '1') {
    $debugReservation = New-Object System.Net.Sockets.TcpListener ([System.Net.IPAddress]::Loopback), 0
    $debugReservation.Start()
    $debugPort = $debugReservation.LocalEndpoint.Port
    $debugReservation.Stop()
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-address=127.0.0.1 --remote-debugging-port=$debugPort --enable-logging --log-file=`"$browserLog`""
}
# Windows PowerShell exposes the system UI Automation assemblies without extra packages.
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$timeline = [ordered]@{ started = [DateTime]::UtcNow.ToString('o') }
function Save-WindowEvidence([string]$phase) {
    New-Item -ItemType Directory -Path test-results -Force | Out-Null
    $record = [ordered]@{ phase = $phase; at = [DateTime]::UtcNow.ToString('o'); timeline = $timeline }
    try {
        $app.Refresh()
        $record.pid = $app.Id
        $record.exited = $app.HasExited
        $record.windowHandle = $app.MainWindowHandle.ToInt64()
        $record.windowTitle = $app.MainWindowTitle
        $record.responding = $app.Responding
        $nodes = New-Object System.Collections.ArrayList
        function Read-UiTree($element, [int]$depth) {
            if ($null -eq $element -or $depth -gt 12 -or $nodes.Count -ge 250) { return }
            $value = $element.Current
            [void]$nodes.Add(@{ depth = $depth; name = $value.Name; type = $value.ControlType.ProgrammaticName; enabled = $value.IsEnabled; offscreen = $value.IsOffscreen })
            $children = $element.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
            foreach ($child in $children) { Read-UiTree $child ($depth + 1) }
        }
        if ($app.MainWindowHandle -ne 0) { Read-UiTree ([System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)) 0 }
        $record.controls = @($nodes)
        $record.webviews = @(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" -OperationTimeoutSec 3 | Select-Object ProcessId, ParentProcessId, Name)
    } catch { $record.observationError = $_.Exception.Message }
    try {
        $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
        $image = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
        $graphics = [System.Drawing.Graphics]::FromImage($image)
        try { $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size); $image.Save((Join-Path $PWD "test-results/windows-$phase.png")) }
        finally { $graphics.Dispose(); $image.Dispose() }
    } catch { $record.screenshotError = $_.Exception.Message }
    $record | ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 "test-results/windows-$phase.json"
    if ($debugPort) { node scripts/windows-webview-evidence.mjs $debugPort "test-results/windows-$phase" }
}
try {
    $installer = Start-Process -FilePath $installers[0].FullName -ArgumentList @('/S', "/D=$installDir") -Wait -PassThru
    if ($installer.ExitCode -ne 0) { throw "NSIS install failed: $($installer.ExitCode)" }
    $binary = Join-Path $installDir 'kubo.exe'
    if (!(Test-Path $binary)) { throw 'Installed executable is missing.' }
    # The diagnostic-only workflow also starts on a fresh runner. Warm actual Node
    # installations before the same strict installed-binary diagnostic assertion.
    $nodePaths = @((Get-Command node).Source, (Join-Path $env:ProgramFiles 'nodejs/node.exe')) | Select-Object -Unique
    foreach ($nodePath in $nodePaths) {
        if (Test-Path $nodePath) {
            & $nodePath --version
            if ($LASTEXITCODE -ne 0) { throw "Node warmup failed: $nodePath" }
        }
    }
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
    # HWND/title can exist while WebView2 and React are still starting. Require real UI.
    $deadline = [DateTime]::UtcNow.AddSeconds(60)
    $ready = $false
    $refreshName = "Actualizar diagn$([char]0x00f3)stico"
    do {
        $app.Refresh()
        if ($app.HasExited) { throw 'Installed app exited before its renderer became ready.' }
        try {
            $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
            $buttonType = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
            $refreshCondition = [System.Windows.Automation.AndCondition]::new($buttonType, [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $refreshName))
            $homeCondition = [System.Windows.Automation.AndCondition]::new($buttonType, [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, 'Inicio'))
            $refresh = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $refreshCondition)
            $homeButton = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $homeCondition)
            $ready = $null -ne $refresh -and $null -ne $homeButton -and $refresh.Current.IsEnabled -and !$refresh.Current.IsOffscreen -and !$homeButton.Current.IsOffscreen
        } catch { $ready = $false }
        if (!$ready) { Start-Sleep -Milliseconds 250 }
    } while (!$ready -and [DateTime]::UtcNow -lt $deadline)
    $timeline.readinessChecked = [DateTime]::UtcNow.ToString('o')
    if ($ready) { $timeline.rendererReady = $timeline.readinessChecked }
    Save-WindowEvidence 'before-close'
    if (!$ready) { throw 'Installed app renderer/diagnostics did not become ready; see UI evidence.' }
    $timeline.closeRequested = [DateTime]::UtcNow.ToString('o')
    if (!$app.CloseMainWindow()) { throw 'Could not request normal app close.' }
    if (!$app.WaitForExit(15000)) { Save-WindowEvidence 'close-timeout'; throw 'Installed app did not close normally; see UI evidence.' }
    $timeline.closed = [DateTime]::UtcNow.ToString('o')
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
        rendererReady = 'passed'
        timeline = $timeline
        normalClose = 'passed'
        uninstall = 'passed'
        preservedData = 'passed'
        hostOS = 'GitHub Actions Windows Server 2022; Windows 11 acceptance remains pending'
    } | ConvertTo-Json | Set-Content -Encoding utf8 test-results/windows-installer.json
} finally {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $previousBrowserArguments
    if ($null -ne $app) { $app.Refresh(); if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() } }
    # Only the unique marker created by this test; never remove a data directory.
    if ($sentinel -and (Test-Path $sentinel)) { Remove-Item $sentinel }
}
