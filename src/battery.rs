use eframe::egui;
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[derive(Clone)]
struct State {
    last: Instant,
    data: Arc<Mutex<Option<Result<serde_json::Value, String>>>>,
}
pub fn show(ui: &mut egui::Ui) {
    ui.heading("Battery & device diagnostics");
    ui.label("Live firmware readings refresh every 30 seconds. No power settings are changed by this page.");
    let id = egui::Id::new("battery_diagnostics");
    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<State>(id))
        .unwrap_or(State {
            last: Instant::now() - Duration::from_secs(60),
            data: Arc::new(Mutex::new(None)),
        });
    if state.last.elapsed() >= Duration::from_secs(30) {
        state.last = Instant::now();
        let shared = state.data.clone();
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            let output = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-Command",
                    include_str!("battery-status.ps1"),
                ])
                .creation_flags(0x08000000)
                .output();
            let result = output.map_err(|e| e.to_string()).and_then(|o| {
                if o.status.success() {
                    serde_json::from_slice::<serde_json::Value>(&o.stdout)
                        .map_err(|e| e.to_string())
                } else {
                    Err(String::from_utf8_lossy(&o.stderr).into_owned())
                }
            });
            if let Ok(mut data) = shared.lock() {
                *data = Some(result);
            }
            ctx.request_repaint();
        });
    }
    let result = state.data.lock().ok().and_then(|d| d.clone());
    ui.ctx().data_mut(|d| d.insert_temp(id, state));
    match result {
        None => {
            ui.spinner();
            ui.label("Reading battery firmware...");
        }
        Some(Err(error)) => {
            ui.label(format!("Readings unavailable: {error}"));
        }
        Some(Ok(data)) => {
            let number = |key: &str| {
                data[key]
                    .as_f64()
                    .filter(|v| v.is_finite() && *v >= 0.0 && *v < 4_294_967_295.0)
            };
            let capacity = |key: &str| {
                number(key)
                    .filter(|v| *v > 0.0)
                    .map(|v| format!("{:.1} Wh", v / 1000.0))
                    .unwrap_or("N/A".into())
            };
            let wear = number("full")
                .zip(number("design"))
                .filter(|(f, d)| *d > 0.0 && *f > 0.0)
                .map(|(f, d)| format!("{:.1}%", (100.0 - f / d * 100.0).clamp(0.0, 100.0)))
                .unwrap_or("N/A".into());
            let discharge = if data["discharging"].as_bool() == Some(true) {
                number("discharge")
                    .map(|v| format!("{:.2} W", v / 1000.0))
                    .unwrap_or("N/A".into())
            } else {
                "Not discharging".into()
            };
            let gpu = match data["gpuCode"].as_u64() {
                Some(0) => "Enabled / ready (not a sleep-state measurement)",
                Some(22) => "Disabled; application access blocked",
                Some(_) => "Device reports a problem",
                None => "Unavailable",
            };
            let online = data["acOnline"].as_bool();
            let charging = data["charging"].as_bool();
            let discharging = data["discharging"].as_bool();
            let supply = match (online, charging, discharging) {
                (Some(true), _, Some(true)) => "Plugged in; battery also supplying power",
                (Some(true), Some(true), _) => "AC adapter connected; battery charging",
                (Some(true), Some(false), Some(false)) => {
                    "AC adapter connected; battery not charging or discharging"
                }
                (Some(false), _, Some(true)) => "Running on battery",
                (Some(false), _, _) => "AC adapter disconnected",
                _ => "Power source unavailable",
            };
            let charge = if charging == Some(true) {
                number("charge")
                    .filter(|v| *v > 0.0)
                    .map(|v| format!("{:.2} W", v / 1000.0))
                    .unwrap_or("N/A (firmware did not report a rate)".into())
            } else if charging == Some(false) {
                "Not charging".into()
            } else {
                "N/A".into()
            };
            let total = if online == Some(false) && discharging == Some(true) {
                number("discharge")
                    .filter(|v| *v > 0.0)
                    .map(|v| format!("{:.2} W from battery (not wall power)", v / 1000.0))
                    .unwrap_or("N/A".into())
            } else {
                "N/A on AC: input-power sensor or external meter required".into()
            };
            egui::Grid::new("battery_data")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for (label, value) in [
                        ("Power source", supply.into()),
                        ("Battery charging power", charge),
                        ("Laptop power draw", total),
                        ("Design capacity", capacity("design")),
                        ("Full-charge capacity", capacity("full")),
                        ("Estimated battery wear", wear),
                        ("Remaining energy", capacity("remaining")),
                        ("Battery discharge", discharge),
                        (
                            "Cycle count",
                            number("cycles")
                                .map(|v| format!("{v:.0}"))
                                .unwrap_or("N/A".into()),
                        ),
                        ("NVIDIA device", gpu.into()),
                    ] {
                        ui.label(label);
                        ui.label(value);
                        ui.end_row();
                    }
                });
            ui.label("Battery watts are reported by the battery firmware. Compare modes using the same workload, brightness, and charger state; readings while plugged in cannot establish battery savings.");
            ui.label("Adapter connected does not prove hardware battery bypass. Charging watts measure power entering the battery, not total adapter output. CPU + GPU watts exclude the screen, memory, storage, and other components.");
        }
    }
}
