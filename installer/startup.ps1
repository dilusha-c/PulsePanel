param([switch]$Remove,[switch]$Stop,[switch]$ValidateOnly)
$ErrorActionPreference='Stop'
$identity=[Security.Principal.WindowsIdentity]::GetCurrent()
$name='PulsePanel-'+$identity.User.Value
if($Stop){
    $paths=@('pulse-panel.exe','SensorHelper.exe','PresentMon.exe') | ForEach-Object {Join-Path $PSScriptRoot $_}
    Get-CimInstance Win32_Process | Where-Object {$_.ExecutablePath -and $paths -contains $_.ExecutablePath} | ForEach-Object {Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue}
    exit
}
if($Remove){Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue;exit}
$action=New-ScheduledTaskAction -Execute (Join-Path $PSScriptRoot 'pulse-panel.exe') -Argument '--tray' -WorkingDirectory $PSScriptRoot
$trigger=New-ScheduledTaskTrigger -AtLogOn -User $identity.Name
$principal=New-ScheduledTaskPrincipal -UserId $identity.Name -LogonType Interactive -RunLevel Highest
$settings=New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew -StartWhenAvailable
if($ValidateOnly){[pscustomobject]@{Task=$name;Executable=$action.Execute;Arguments=$action.Arguments;RunLevel=$principal.RunLevel;LogonType=$principal.LogonType;AllowBattery=(-not $settings.DisallowStartIfOnBatteries);KeepRunningOnBattery=(-not $settings.StopIfGoingOnBatteries)} | ConvertTo-Json;exit}
Register-ScheduledTask -TaskName $name -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Description 'PulsePanel monitoring and power profiles; starts in the tray after sign-in.' -Force | Out-Null
