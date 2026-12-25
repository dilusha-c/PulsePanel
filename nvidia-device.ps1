param([switch]$Enable)
$ErrorActionPreference = 'Stop'
$deviceId = 'PCI\VEN_10DE&DEV_25AC&SUBSYS_8DCD103C&REV_A1\4&143802D4&0&0008'
$log = Join-Path $PSScriptRoot 'nvidia-device-result.txt'
try {
    if (-not $Enable) {
        $intel = Get-PnpDevice -Class Display -PresentOnly | Where-Object { $_.FriendlyName -eq 'Intel(R) UHD Graphics' -and $_.Status -eq 'OK' }
        if (-not $intel) { throw 'Intel graphics is not ready; NVIDIA was not disabled.' }
        $output = & pnputil.exe /disable-device $deviceId 2>&1
    } else {
        $output = & pnputil.exe /enable-device $deviceId 2>&1
    }
    if ($LASTEXITCODE -ne 0) { throw ($output -join [Environment]::NewLine) }
    $problem = (Get-PnpDeviceProperty -InstanceId $deviceId -KeyName DEVPKEY_Device_ProblemCode).Data
    if (-not $Enable -and $problem -ne 22) { throw "Disable was not confirmed. Device problem code: $problem" }
    if ($Enable -and $problem -ne 0) { throw "Enable was not confirmed. Device problem code: $problem" }
    ('Verified NVIDIA ' + $(if ($Enable) {'enabled'} else {'disabled'}) + '. Problem code: ' + $problem) | Set-Content -LiteralPath $log
} catch {
    $_.Exception.Message | Set-Content -LiteralPath $log
    exit 1
}
