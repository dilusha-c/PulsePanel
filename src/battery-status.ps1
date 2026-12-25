$ErrorActionPreference='Stop'
$status=Get-CimInstance -Namespace root/wmi -ClassName BatteryStatus -ErrorAction SilentlyContinue | Select-Object -First 1
$design=Get-CimInstance -Namespace root/wmi -ClassName BatteryStaticData -ErrorAction SilentlyContinue | Select-Object -First 1
$full=Get-CimInstance -Namespace root/wmi -ClassName BatteryFullChargedCapacity -ErrorAction SilentlyContinue | Select-Object -First 1
$cycles=Get-CimInstance -Namespace root/wmi -ClassName BatteryCycleCount -ErrorAction SilentlyContinue | Select-Object -First 1
$gpu=Get-PnpDevice -Class Display -PresentOnly | Where-Object {$_.InstanceId -like 'PCI\VEN_10DE*'} | Select-Object -First 1
$gpuCode=if($gpu){(Get-PnpDeviceProperty -InstanceId $gpu.InstanceId -KeyName DEVPKEY_Device_ProblemCode).Data}else{$null}
@{design=$design.DesignedCapacity;full=$full.FullChargedCapacity;remaining=$status.RemainingCapacity;discharge=$status.DischargeRate;discharging=$status.Discharging;charge=$status.ChargeRate;charging=$status.Charging;acOnline=$status.PowerOnline;cycles=$cycles.CycleCount;gpuCode=$gpuCode} | ConvertTo-Json -Compress
