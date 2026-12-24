$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    dotnet publish sensor-helper/SensorHelper.csproj -c Release
    if ($LASTEXITCODE -ne 0) { throw 'Sensor helper build failed.' }
    cargo build --release --target-dir build-output
    if ($LASTEXITCODE -ne 0) { throw 'PulsePanel build failed.' }
    Copy-Item sensor-helper-dist/SensorHelper.exe build-output/release/SensorHelper.exe -Force
    Copy-Item sensor-helper-dist/*Helper.dll build-output/release/ -Force
    Copy-Item third-party/PresentMon.exe build-output/release/PresentMon.exe -Force
    Copy-Item third-party/PresentMon-LICENSE.txt build-output/release/PresentMon-LICENSE.txt -Force
    Start-Process -FilePath (Join-Path $PSScriptRoot 'build-output/release/pulse-panel.exe') -Verb RunAs -Wait
} finally {
    Pop-Location
}
