param([switch]$BuildOnly)
$ErrorActionPreference = 'Stop'
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($identity)
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    # Existing hardware helpers run elevated, so replacing them needs the same access.
    $launchArguments = @('-NoProfile', '-File', ('"' + $PSCommandPath + '"'))
    if ($BuildOnly) { $launchArguments += '-BuildOnly' }
    $elevated = Start-Process powershell.exe -Verb RunAs -ArgumentList $launchArguments -PassThru -Wait
    exit $elevated.ExitCode
}
Push-Location $PSScriptRoot
try {
    $releaseDirectory = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'build-output/release'))
    $ownedExecutables = @('pulse-panel.exe', 'rusty-monitor.exe', 'SensorHelper.exe', 'PresentMon.exe') |
        ForEach-Object { [IO.Path]::Combine($releaseDirectory, $_) }
    # Match full paths so other monitors and sensor tools are left alone.
    $ownedProcesses = @(Get-CimInstance Win32_Process | Where-Object {
        $_.ExecutablePath -and $ownedExecutables -contains $_.ExecutablePath
    })
    foreach ($ownedProcess in $ownedProcesses) {
        $running = Get-Process -Id $ownedProcess.ProcessId -ErrorAction SilentlyContinue
        if ($running) {
            Write-Host ('Stopping previous PulsePanel component: ' + $ownedProcess.Name)
            Stop-Process -InputObject $running -Force -ErrorAction Stop
            $running.WaitForExit()
        }
    }
    dotnet publish sensor-helper/SensorHelper.csproj -c Release
    if ($LASTEXITCODE -ne 0) { throw 'Sensor helper build failed.' }
    cargo build --release --target-dir build-output
    if ($LASTEXITCODE -ne 0) { throw 'PulsePanel build failed.' }
    Copy-Item sensor-helper-dist/SensorHelper.exe build-output/release/SensorHelper.exe -Force
    Copy-Item sensor-helper-dist/*Helper.dll build-output/release/ -Force
    Copy-Item third-party/PresentMon.exe build-output/release/PresentMon.exe -Force
    Copy-Item third-party/PresentMon-LICENSE.txt build-output/release/PresentMon-LICENSE.txt -Force
    if (-not $BuildOnly) { Start-Process -FilePath (Join-Path $PSScriptRoot 'build-output/release/pulse-panel.exe') -Verb RunAs -Wait }
} finally {
    Pop-Location
}
