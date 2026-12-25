using System.Text.Json;
using System.Management;
using LibreHardwareMonitor.Hardware;

var computer = new Computer {
    IsCpuEnabled = true,
    IsMotherboardEnabled = true,
    IsControllerEnabled = true,
    IsGpuEnabled = !args.Contains("--no-gpu")
};
var interval = args.Length > 0 && int.TryParse(args[0], out var ms) ? Math.Clamp(ms, 1000, 5000) : 2000;
try { computer.Open(); }
catch (Exception e) { Console.Error.WriteLine(e.Message); return; }
if (args.Contains("--diagnose")) { Console.WriteLine(computer.GetReport()); return; }
if (args.Length > 1 && args[0] == "--diagnose-file") { File.WriteAllText(args[1], computer.GetReport()); return; }
if (args.Contains("--fan-probe")) {
    for (var fan=0; fan<2; fan++) Console.WriteLine($"Fan {fan}: {HpFanReader.Probe(fan)}");
    return;
}

while (true) {
    try {
        var sensors = new List<object>();
        foreach (var hardware in computer.Hardware) Collect(hardware, sensors);
        for (var fan=0; fan<2; fan++) {
            var rpm=HpFanReader.ReadRpm(fan);
            if (rpm is >= 0 and < 10000) sensors.Add(new {hardware="HpVictus", type="Fan", name=fan==0?"CPU fan":"GPU fan", value=(float)rpm.Value});
        }
        Console.WriteLine(JsonSerializer.Serialize(sensors));
        Console.Out.Flush();
        if (args.Contains("--once")) break;
        Thread.Sleep(interval);
    } catch (Exception e) { Console.Error.WriteLine(e.Message); Thread.Sleep(3000); }
}

static void Collect(IHardware hardware, List<object> sensors) {
    hardware.Update();
    foreach (var sensor in hardware.Sensors) {
        if (sensor.SensorType is not (SensorType.Temperature or SensorType.Power or SensorType.Fan or SensorType.Clock or SensorType.Load or SensorType.SmallData)) continue;
        if (sensor.Value is float value)
            sensors.Add(new { hardware = hardware.HardwareType.ToString(), type = sensor.SensorType.ToString(), name = sensor.Name, value });
    }
    foreach (var child in hardware.SubHardware) Collect(child, sensors);
}

static class HpFanReader {
    private static readonly bool SupportedBoard=IsSupportedBoard();
    private static bool IsSupportedBoard() {
        try {
            using var search=new ManagementObjectSearcher("SELECT Product FROM Win32_BaseBoard");
            using var boards=search.Get();
            foreach (ManagementObject board in boards) { using(board) { if (string.Equals(board["Product"]?.ToString(),"8DCD",StringComparison.OrdinalIgnoreCase)) return true; } }
        } catch { }
        return false;
    }
    public static string Probe(int fan) {
        var result=Query(fan);
        return result is null ? "unavailable" : $"code={result.Value.code}, data={Convert.ToHexString(result.Value.data)}";
    }
    public static int? ReadRpm(int fan) {
        if (!SupportedBoard) return null;
        var result=Query(fan);
        if (result is null || result.Value.code!=0 || result.Value.data.Length<4) return null;
        var data=result.Value.data;
        var rpm=(data[2]<<8)|data[3];
        return rpm is >= 0 and < 10000 ? rpm : null;
    }
    private static (int code,byte[] data)? Query(int fan) {
        try {
            var scope=new ManagementScope(@"\\.\root\wmi"); scope.Connect();
            using var cls=new ManagementClass(scope,new ManagementPath("hpqBIntM"),null);
            using var instances=cls.GetInstances();
            foreach (ManagementObject instance in instances) {
                using (instance) {
                    if (!instance["InstanceName"].ToString()!.Contains(@"ACPI\PNP0C14")) continue;
                    using var inputClass=new ManagementClass(scope,new ManagementPath("hpqBDataIn"),null);
                    using var input=inputClass.CreateInstance();
                    input["Sign"]=new byte[]{0x53,0x45,0x43,0x55};
                    input["Command"]=(uint)0x20008;
                    input["CommandType"]=(uint)0x11;
                    input["Size"]=(uint)4;
                    input["hpqBData"]=new byte[]{(byte)fan,0,0,0};
                    using var parameters=instance.GetMethodParameters("hpqBIOSInt4");
                    parameters["InData"]=input;
                    using var output=instance.InvokeMethod("hpqBIOSInt4",parameters,null);
                    var data=output?["OutData"] as ManagementBaseObject;
                    if(data is null) return null;
                    return (Convert.ToInt32(data["rwReturnCode"]),data["Data"] as byte[] ?? Array.Empty<byte>());
                }
            }
        } catch { }
        return null;
    }
}

