use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Mode {
    Efficiency,
    Balanced,
    Performance,
}
impl Mode {
    fn guid(self) -> Guid {
        match self {
            Self::Efficiency => Guid(
                0x961cc777,
                0x2547,
                0x4f9d,
                [0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b, 0x8a, 0x7a],
            ),
            Self::Balanced => Guid(0, 0, 0, [0; 8]),
            Self::Performance => Guid(
                0xded574b5,
                0x45a0,
                0x4f42,
                [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38],
            ),
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Boost {
    Auto,
    Enabled,
    Disabled,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub mode: Mode,
    pub hz: u32,
    pub boost: Boost,
}
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub hp_modes: bool,
    pub auto_nvidia: bool,
    pub enabled: bool,
    pub ac: Profile,
    pub battery: Profile,
    pub low_enabled: bool,
    pub low_percent: u8,
    pub notify: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            hp_modes: true,
            auto_nvidia: true,
            enabled: false,
            ac: Profile {
                mode: Mode::Balanced,
                hz: 0,
                boost: Boost::Auto,
            },
            battery: Profile {
                mode: Mode::Efficiency,
                hz: 60,
                boost: Boost::Disabled,
            },
            low_enabled: true,
            low_percent: 20,
            notify: true,
        }
    }
}
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Guid(u32, u16, u16, [u8; 8]);
#[repr(C)]
#[derive(Default)]
struct PowerStatus {
    ac: u8,
    flags: u8,
    percent: u8,
    reserved: u8,
    life: u32,
    full: u32,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetSystemPowerStatus(status: *mut PowerStatus) -> i32;
}
#[link(name = "powrprof")]
unsafe extern "system" {
    fn PowerGetActiveScheme(root: usize, scheme: *mut *mut Guid) -> u32;
    fn PowerReadACValueIndex(
        root: usize,
        scheme: *const Guid,
        sub: *const Guid,
        setting: *const Guid,
        value: *mut u32,
    ) -> u32;
    fn PowerReadDCValueIndex(
        root: usize,
        scheme: *const Guid,
        sub: *const Guid,
        setting: *const Guid,
        value: *mut u32,
    ) -> u32;
    fn PowerWriteACValueIndex(
        root: usize,
        scheme: *const Guid,
        sub: *const Guid,
        setting: *const Guid,
        value: u32,
    ) -> u32;
    fn PowerWriteDCValueIndex(
        root: usize,
        scheme: *const Guid,
        sub: *const Guid,
        setting: *const Guid,
        value: u32,
    ) -> u32;
    fn PowerSetActiveScheme(root: usize, scheme: *const Guid) -> u32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(memory: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
    fn LoadLibraryW(name: *const u16) -> *mut std::ffi::c_void;
    fn GetProcAddress(module: *mut std::ffi::c_void, name: *const u8) -> *mut std::ffi::c_void;
    fn FreeLibrary(module: *mut std::ffi::c_void) -> i32;
}
fn current_overlay() -> Result<Guid, String> {
    unsafe {
        let name: Vec<u16> = "powrprof.dll\0".encode_utf16().collect();
        let module = LoadLibraryW(name.as_ptr());
        if module.is_null() {
            return Err("Windows power modes unavailable".into());
        }
        let proc = GetProcAddress(module, c"PowerGetActualOverlayScheme".as_ptr().cast());
        if proc.is_null() {
            FreeLibrary(module);
            return Err("Windows power mode API unavailable".into());
        }
        let get: unsafe extern "system" fn(*mut Guid) -> u32 = std::mem::transmute(proc);
        let mut mode = Mode::Balanced.guid();
        let result = get(&mut mode);
        FreeLibrary(module);
        if result == 0 {
            Ok(mode)
        } else {
            Err(format!("Cannot read power mode ({result})"))
        }
    }
}
fn set_overlay(mode: Guid) -> Result<(), String> {
    unsafe {
        let name: Vec<u16> = "powrprof.dll\0".encode_utf16().collect();
        let module = LoadLibraryW(name.as_ptr());
        if module.is_null() {
            return Err("Windows power modes unavailable".into());
        }
        let address = GetProcAddress(module, c"PowerSetActiveOverlayScheme".as_ptr().cast());
        if address.is_null() {
            FreeLibrary(module);
            return Err("Windows power mode control unavailable".into());
        }
        let set: unsafe extern "system" fn(Guid) -> u32 = std::mem::transmute(address);
        let result = set(mode);
        FreeLibrary(module);
        if result == 0 {
            Ok(())
        } else if result == 5 {
            Err("Windows denied the power-mode change. Restart PulsePanel using run.ps1 and accept administrator access.".into())
        } else {
            Err(format!("Windows rejected power mode ({result})"))
        }
    }
}
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplaySettingsW(device: *const u16, mode: u32, data: *mut u8) -> i32;
    fn ChangeDisplaySettingsW(data: *mut u8, flags: u32) -> i32;
}
const SUB: Guid = Guid(
    0x54533251,
    0x82be,
    0x4824,
    [0x96, 0xc1, 0x47, 0xb6, 0x0b, 0x74, 0x0d, 0x00],
);
const BOOST: Guid = Guid(
    0xbe337238,
    0x0d82,
    0x4146,
    [0xa9, 0x60, 0x4f, 0x37, 0x49, 0xd4, 0x70, 0xc7],
);
const COOLING: Guid = Guid(
    0x94d3a615,
    0xa899,
    0x4ac5,
    [0xae, 0x2b, 0xe4, 0xd8, 0xf6, 0x34, 0x36, 0x7f],
);
fn cooling_values(scheme: &Guid) -> Option<[u32; 2]> {
    unsafe {
        let (mut ac, mut dc) = (0, 0);
        if PowerReadACValueIndex(0, scheme, &SUB, &COOLING, &mut ac) == 0
            && PowerReadDCValueIndex(0, scheme, &SUB, &COOLING, &mut dc) == 0
        {
            Some([ac, dc])
        } else {
            None
        }
    }
}
fn write_cooling(scheme: &Guid, values: [u32; 2]) -> Result<(), String> {
    unsafe {
        if PowerWriteACValueIndex(0, scheme, &SUB, &COOLING, values[0]) != 0
            || PowerWriteDCValueIndex(0, scheme, &SUB, &COOLING, values[1]) != 0
            || PowerSetActiveScheme(0, scheme) != 0
        {
            return Err("Windows rejected cooling policy".into());
        }
        if cooling_values(scheme) != Some(values) {
            return Err("Cooling policy readback did not match".into());
        }
        Ok(())
    }
}
fn display() -> Result<[u8; 220], String> {
    let mut d = [0u8; 220];
    d[68..70].copy_from_slice(&220u16.to_le_bytes());
    if unsafe { EnumDisplaySettingsW(std::ptr::null(), u32::MAX, d.as_mut_ptr()) } == 0 {
        Err("Cannot read display mode".into())
    } else {
        Ok(d)
    }
}
fn hz(d: &[u8; 220]) -> u32 {
    u32::from_le_bytes(d[184..188].try_into().unwrap())
}
fn refresh(rate: u32) -> Result<(), String> {
    if rate == 0 {
        return Ok(());
    }
    let mut d = display()?;
    d[184..188].copy_from_slice(&rate.to_le_bytes());
    d[72..76].copy_from_slice(&0x00400000u32.to_le_bytes());
    let test = unsafe { ChangeDisplaySettingsW(d.as_mut_ptr(), 2) };
    if test != 0 {
        return Err(format!("Display does not support {rate} Hz ({test})"));
    }
    let result = unsafe { ChangeDisplaySettingsW(d.as_mut_ptr(), 0) };
    if result == 0 {
        let actual = hz(&display()?);
        if actual.abs_diff(rate) > 1 {
            return Err(format!(
                "Requested {rate} Hz, Windows still reports {actual} Hz"
            ));
        }
        Ok(())
    } else {
        Err(format!("Refresh rate rejected ({result})"))
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Original {
    #[serde(default)]
    cooling: Option<[u32; 2]>,
    overlay: Guid,
    scheme: Guid,
    ac: u32,
    dc: u32,
    hz: u32,
}
fn path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default())
        .join("RustyMonitor/performance-original.json")
}
fn capture() -> Result<Original, String> {
    unsafe {
        let mut scheme = std::ptr::null_mut();
        let o = current_overlay()?;
        if PowerGetActiveScheme(0, &mut scheme) != 0 {
            return Err("Cannot read power plan".into());
        }
        let s = *scheme;
        LocalFree(scheme.cast());
        let (mut ac, mut dc) = (0, 0);
        if PowerReadACValueIndex(0, &s, &SUB, &BOOST, &mut ac) != 0
            || PowerReadDCValueIndex(0, &s, &SUB, &BOOST, &mut dc) != 0
        {
            return Err("CPU boost control unavailable; no settings changed".into());
        }
        Ok(Original {
            cooling: cooling_values(&s),
            overlay: o,
            scheme: s,
            ac,
            dc,
            hz: hz(&display()?),
        })
    }
}
fn write_boost(original: &Original, ac: u32, dc: u32) -> Result<(), String> {
    unsafe {
        if PowerWriteACValueIndex(0, &original.scheme, &SUB, &BOOST, ac) != 0
            || PowerWriteDCValueIndex(0, &original.scheme, &SUB, &BOOST, dc) != 0
            || PowerSetActiveScheme(0, &original.scheme) != 0
        {
            Err("Cannot apply CPU boost settings".into())
        } else {
            Ok(())
        }
    }
}
fn snapshot() -> Result<Original, String> {
    let p = path();
    if p.exists() {
        let mut original: Original =
            serde_json::from_slice(&std::fs::read(&p).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if original.cooling.is_none() {
            original.cooling = cooling_values(&original.scheme);
            std::fs::write(&p, serde_json::to_vec(&original).unwrap())
                .map_err(|e| e.to_string())?;
        }
        return Ok(original);
    }
    let o = capture()?;
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(p, serde_json::to_vec(&o).unwrap()).map_err(|e| e.to_string())?;
    Ok(o)
}
fn apply(p: &Profile) -> Result<(), String> {
    let original = snapshot()?;
    efficiency_controls(p.mode == Mode::Efficiency)?;
    let value = match p.boost {
        Boost::Auto => None,
        Boost::Enabled => Some(1),
        Boost::Disabled => Some(0),
    };
    write_boost(
        &original,
        value.unwrap_or(original.ac),
        value.unwrap_or(original.dc),
    )?;
    if let Some(previous) = original.cooling {
        write_cooling(
            &original.scheme,
            if p.mode == Mode::Efficiency {
                [0, 0]
            } else {
                previous
            },
        )?;
    }
    set_overlay(p.mode.guid())?;
    if current_overlay()? != p.mode.guid() {
        return Err("Windows did not retain the requested power mode; another controller may be overriding it".into());
    }
    refresh(p.hz)
}
fn hp_mode(performance: bool) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let script = format!(
        "& {{ {} }} -Performance:${}",
        include_str!("hp-performance.ps1"),
        if performance { "true" } else { "false" }
    );
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().into())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).trim().into())
    }
}
fn switch_nvidia(enable: bool) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let script = format!(
        "& {{ {} }} -Enable:${}",
        include_str!("gpu-device.ps1"),
        if enable { "true" } else { "false" }
    );
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().into())
    } else {
        Err(format!(
            "NVIDIA switching failed: {}. Run PulsePanel as administrator.",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}
fn efficiency_controls(enable:bool)->Result<(),String>{
    use std::os::windows::process::CommandExt;
    let script=format!("& {{ {} }} -Enable:${}",include_str!("efficiency.ps1"),enable);
    let output=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command",&script]).creation_flags(0x08000000).output().map_err(|e|e.to_string())?;
    if output.status.success(){Ok(())}else{Err(format!("System efficiency controls: {}",String::from_utf8_lossy(&output.stderr)))}
}
fn restore() -> Result<(), String> {
    efficiency_controls(false)?;
    let o: Original = serde_json::from_slice(
        &std::fs::read(path()).map_err(|_| "No saved original settings to restore".to_string())?,
    )
    .map_err(|e| e.to_string())?;
    write_boost(&o, o.ac, o.dc)?;
    if let Some(previous) = o.cooling {
        write_cooling(&o.scheme, previous)?;
    }
    set_overlay(o.overlay)?;
    refresh(o.hz)?;
    std::fs::remove_file(path()).map_err(|e| e.to_string())?;
    Ok(())
}
pub struct Runtime {
    actual: String,
    pub gpu_status: String,
    last: Instant,
    last_profile: Option<Profile>,
    pub efficiency: bool,
    pub source: String,
    pub status: String,
    ac: Option<bool>,
    result: Arc<Mutex<Option<Result<String, String>>>>,
    busy: bool,
}
fn select_profile(c: &Config, ac: bool, percent: u8) -> Profile {
    let mut profile = if ac { c.ac.clone() } else { c.battery.clone() };
    if !ac && c.low_enabled && percent <= c.low_percent {
        profile = Profile {
            mode: Mode::Efficiency,
            hz: 60,
            boost: Boost::Disabled,
        };
    }
    profile
}
impl Default for Runtime {
    fn default() -> Self {
        Self {
            gpu_status: "GPU activity not sampled yet".into(),
            actual: "Checking Windows settings...".into(),
            last: Instant::now() - Duration::from_secs(10),
            last_profile: None,
            efficiency: false,
            source: "Detecting power source".into(),
            status: "Automatic profiles are off".into(),
            ac: None,
            result: Arc::new(Mutex::new(None)),
            busy: false,
        }
    }
}
impl Runtime {
    pub fn current_mode(&self, c: &Config) -> Mode {
        let mut power = PowerStatus::default();
        let ac = unsafe { GetSystemPowerStatus(&mut power) } != 0 && power.ac == 1;
        if ac { c.ac.mode } else { c.battery.mode }
    }
    pub fn set_current_mode(&mut self, c: &mut Config, mode: Mode) -> bool {
        let mut power = PowerStatus::default();
        if unsafe { GetSystemPowerStatus(&mut power) } == 0 || power.ac == 255 {
            self.status = "Cannot detect charger state; no profile changed".into();
            return false;
        }
        let profile = preset(mode);
        if power.ac == 1 { c.ac = profile.clone(); } else { c.battery = profile.clone(); }
        c.enabled = true;
        // Apply immediately for tray/menu/hotkey changes. Waiting for the
        // periodic battery poll made the shortcut appear to do nothing.
        if !self.busy {
            self.last_profile = Some(profile.clone());
            self.last = Instant::now();
        } else {
            self.invalidate();
        }
        self.job(Some(profile), c.auto_nvidia, c.hp_modes);
        true
    }
    pub fn battery_label(&self) -> String {
        format!("Battery: {}", self.source)
    }
    pub fn invalidate(&mut self) {
        self.last_profile = None;
        self.last = Instant::now() - Duration::from_secs(10);
    }
    fn job(&mut self, profile: Option<Profile>, auto_nvidia: bool, hp_modes: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.status = if let Some(p) = &profile {
            format!(
                "Applying {:?}; {}",
                p.mode,
                if auto_nvidia {
                    if p.mode == Mode::Efficiency {
                        "disabling NVIDIA..."
                    } else {
                        "enabling NVIDIA..."
                    }
                } else {
                    "updating Windows settings..."
                }
            )
        } else {
            "Restoring settings...".into()
        };
        let result = self.result.clone();
        std::thread::spawn(move || {
            let r = if let Some(p) = profile {
                // Apply responsive Windows/display controls before slower
                // device enumeration and firmware PowerShell operations.
                let windows = apply(&p).and_then(|_| display())
                    .map(|d| format!("Verified {:?} profile; display {} Hz", p.mode, hz(&d)));
                let gpu = if auto_nvidia {
                    switch_nvidia(p.mode != Mode::Efficiency)
                } else {
                    Ok("NVIDIA switching off".into())
                };
                let hp = if hp_modes {
                    hp_mode(p.mode == Mode::Performance)
                } else {
                    Ok("HP firmware control off".into())
                };
                let power = windows
                    .and_then(|power| hp.map(|hp| format!("{power}; {hp}")));
                match (power, gpu) {
                    (Ok(power), Ok(gpu)) => Ok(format!("{power}; {gpu}")),
                    (Err(power), Err(gpu)) => Err(format!("{power}; {gpu}")),
                    (Err(e), _) | (_, Err(e)) => Err(e),
                }
            } else {
                let gpu = if auto_nvidia {
                    switch_nvidia(true)
                } else {
                    Ok(String::new())
                };
                restore().and(gpu).map(|_| "Original power settings restored; NVIDIA enabled when automatic switching is selected".into())
            };
            if let Ok(mut slot) = result.lock() {
                *slot = Some(r);
            }
        });
    }
    pub fn tick(&mut self, c: &Config) {
        let completed = self.result.lock().ok().and_then(|mut slot| slot.take());
        if let Some(result) = completed {
            self.busy = false;
            self.status = match result {
                Ok(s) => s,
                Err(e) => format!("Profile incomplete: {e}"),
            };
        }
        if self.last.elapsed() < Duration::from_secs(2) {
            return;
        }
        self.last = Instant::now();
        let actual_mode = current_overlay()
            .map(|guid| {
                [Mode::Efficiency, Mode::Balanced, Mode::Performance]
                    .into_iter()
                    .find(|mode| mode.guid() == guid)
                    .map(|m| format!("{m:?}"))
                    .unwrap_or("Other".into())
            })
            .unwrap_or("Unavailable".into());
        let actual_hz = display()
            .map(|d| format!("{} Hz", hz(&d)))
            .unwrap_or("Unavailable".into());
        self.actual = format!("Actual Windows mode: {actual_mode} | Display: {actual_hz}");
        let mut power = PowerStatus::default();
        if unsafe { GetSystemPowerStatus(&mut power) } == 0 || power.ac == 255 {
            self.source = "Power source unavailable".into();
            return;
        }
        let ac = power.ac == 1;
        self.ac = Some(ac);
        self.source = format!(
            "{} · {}",
            if ac {
                "Charging / plugged in"
            } else {
                "On battery"
            },
            if power.percent <= 100 {
                format!("{}%", power.percent)
            } else {
                "Battery level unknown".into()
            }
        );
        if !c.enabled {
            self.efficiency = false;
            return;
        }
        let p = select_profile(c, ac, power.percent);
        self.efficiency = p.mode == Mode::Efficiency;
        if self.last_profile.as_ref() != Some(&p) && !self.busy {
            self.last_profile = Some(p.clone());
            self.job(Some(p), c.auto_nvidia, c.hp_modes);
        }
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, c: &mut Config) -> bool {
        let before = c.clone();
        ui.heading("Performance profiles");
        ui.label(&self.actual);
        ui.label(&self.source);
        ui.checkbox(&mut c.enabled, "Automatically apply profiles");
        ui.checkbox(
            &mut c.hp_modes,
            "Control HP firmware performance mode (Victus 8DCD)",
        );
        ui.label("Performance requests HP Performance; Balanced and Efficiency request HP Default. Efficiency also applies PulsePanel's Windows/GPU limits. OMEN Eco and two-way mode synchronization are not verified. Disable OMEN automatic switching to avoid conflicting writes.");
        ui.label("Efficiency uses passive CPU cooling when Windows supports it. Fan RPM stays under firmware temperature control; Balanced and Performance restore your original cooling policy.");
        ui.checkbox(
            &mut c.auto_nvidia,
            "Disable NVIDIA in Efficiency; enable in Balanced / Performance",
        );
        ui.label("Blocks NVIDIA access, including attached displays. Device disable does not prove electrical power-off.");
        for (label, p) in [("Charging", &mut c.ac), ("On battery", &mut c.battery)] {
            ui.group(|ui| {
                ui.strong(label);
                let previous = p.mode;
                mode_ui(ui, &mut p.mode);
                if previous != p.mode {
                    *p = preset(p.mode);
                }
                ui.horizontal(|ui| {
                    ui.label("Refresh rate");
                    for (rate, label) in [(0, "Keep current"), (60, "60 Hz"), (144, "144 Hz")] {
                        ui.selectable_value(&mut p.hz, rate, label);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("CPU boost");
                    for boost in [Boost::Auto, Boost::Enabled, Boost::Disabled] {
                        ui.selectable_value(&mut p.boost, boost, format!("{boost:?}"));
                    }
                });
            });
        }
        ui.checkbox(&mut c.low_enabled, "Efficiency at low battery");
        ui.add(egui::Slider::new(&mut c.low_percent, 5..=50).suffix("%"));
        ui.checkbox(&mut c.notify, "Show profile change notifications");
        ui.label("Current power-source profile · changes are saved");
        ui.horizontal(|ui| {
            for mode in [Mode::Efficiency, Mode::Balanced, Mode::Performance] {
                if ui
                    .selectable_label(self.current_mode(c) == mode, format!("{mode:?}"))
                    .clicked()
                {
                    self.set_current_mode(c, mode);
                }
            }
        });
        ui.label(&self.status);
        if self.efficiency {
            ui.label("NVIDIA polling paused. GPU sleep is unconfirmed; applications or displays may keep it active.");
        } else {
            ui.label(&self.gpu_status);
        }
        ui.add_enabled_ui(!self.busy, |ui| {
            if ui
                .button("Recovery: enable NVIDIA and stop automation")
                .clicked()
            {
                c.enabled = false;
                self.efficiency = false;
                self.last_profile = None;
                self.busy = true;
                self.status = "Recovery: enabling NVIDIA...".into();
                let result = self.result.clone();
                std::thread::spawn(move || {
                    let outcome = switch_nvidia(true);
                    if let Ok(mut slot) = result.lock() {
                        *slot = Some(outcome);
                    }
                });
            }
            if ui.button("Restore original settings").clicked() {
                c.enabled = false;
                self.efficiency = false;
                self.last_profile = None;
                self.job(None, c.auto_nvidia, c.hp_modes);
            }
            if ui.button("Retry / apply now").clicked() {
                c.enabled = true;
                self.last_profile = None;
            }
        });
        if *c != before {
            self.last_profile = None;
        }
        *c != before
    }
}
fn mode_ui(ui: &mut egui::Ui, mode: &mut Mode) {
    ui.horizontal(|ui| {
        for m in [Mode::Efficiency, Mode::Balanced, Mode::Performance] {
            ui.selectable_value(mode, m, format!("{m:?}"));
        }
    });
}
fn preset(mode: Mode) -> Profile {
    match mode {
        Mode::Efficiency => Profile {
            mode,
            hz: 60,
            boost: Boost::Disabled,
        },
        Mode::Balanced => Profile {
            mode,
            hz: 0,
            boost: Boost::Auto,
        },
        Mode::Performance => Profile {
            mode,
            hz: 144,
            boost: Boost::Enabled,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Requires administrator rights; temporarily enables/disables NVIDIA, then restores its initial state"]
    fn live_nvidia_round_trip() {
        use std::os::windows::process::CommandExt;
        let output=std::process::Command::new("powershell.exe").args(["-NoProfile","-Command","$d=@(Get-PnpDevice -Class Display -PresentOnly | Where-Object {$_.InstanceId -like 'PCI\\VEN_10DE*'}); if($d.Count -ne 1){exit 1}; (Get-PnpDeviceProperty -InstanceId $d[0].InstanceId -KeyName DEVPKEY_Device_ProblemCode).Data"]).creation_flags(0x08000000).output().unwrap();
        assert!(output.status.success());
        let code = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse::<u32>()
            .unwrap();
        assert!(
            code == 0 || code == 22,
            "Initial device state is not suitable for testing"
        );
        struct Restore(bool);
        impl Drop for Restore {
            fn drop(&mut self) {
                if let Err(error) = switch_nvidia(self.0) {
                    eprintln!("Device restore failed: {error}");
                }
            }
        }
        let _restore = Restore(code == 0);
        println!("{}", switch_nvidia(true).unwrap());
        println!("{}", switch_nvidia(false).unwrap());
        println!("{}", switch_nvidia(true).unwrap());
    }
    #[test]
    #[ignore = "Temporarily switches Windows modes and refresh rates, restoring them on completion"]
    fn live_profile_switch_and_restore() {
        let original = capture().unwrap();
        struct Restore(Original);
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = set_overlay(self.0.overlay);
                let _ = refresh(self.0.hz);
            }
        }
        let _restore = Restore(original);
        for (mode, rate) in [(Mode::Efficiency, 60), (Mode::Performance, 144)] {
            set_overlay(mode.guid()).unwrap();
            assert!(
                current_overlay().unwrap() == mode.guid(),
                "Windows power mode did not change"
            );
            refresh(rate).unwrap();
            println!(
                "Verified {mode:?}: Windows mode matched, actual refresh={} Hz",
                hz(&display().unwrap())
            );
        }
    }
    #[test]
    #[ignore = "Read-only live Windows hardware check"]
    fn live_windows_capabilities() {
        let original = capture().expect("Windows power and CPU boost settings must be readable");
        assert!(original.hz > 0);
        let mut power = PowerStatus::default();
        assert_ne!(unsafe { GetSystemPowerStatus(&mut power) }, 0);
        println!(
            "Live read-only check: {} Hz, CPU boost AC={}, DC={}, charger={}",
            original.hz, original.ac, original.dc, power.ac
        );
    }
    #[test]
    fn charger_profiles_and_low_battery_priority() {
        let mut config = Config::default();
        config.ac = Profile {
            mode: Mode::Performance,
            hz: 144,
            boost: Boost::Enabled,
        };
        config.battery = Profile {
            mode: Mode::Balanced,
            hz: 0,
            boost: Boost::Auto,
        };
        assert!(select_profile(&config, true, 10) == config.ac);
        assert!(select_profile(&config, false, 80) == config.battery);
        let low = select_profile(&config, false, 20);
        assert_eq!(low.mode, Mode::Efficiency);
        assert_eq!(low.hz, 60);
        assert_eq!(low.boost, Boost::Disabled);
        assert!(select_profile(&config, false, 255) == config.battery);
        assert_eq!(select_profile(&config, false, 80).mode, Mode::Balanced);
        let performance = select_profile(&config, true, 10);
        assert_eq!(performance.hz, 144);
        assert_eq!(performance.boost, Boost::Enabled);
    }
    #[test]
    fn profiles_round_trip_and_default_to_opt_in() {
        let config = Config::default();
        assert!(!config.enabled);
        assert_eq!(config.battery.mode, Mode::Efficiency);
        assert_eq!(config.battery.boost, Boost::Disabled);
        let restored: Config =
            serde_json::from_slice(&serde_json::to_vec(&config).unwrap()).unwrap();
        assert!(restored == config);
    }
    #[test]
    fn backup_keeps_independent_charger_and_battery_boost() {
        let original = Original {
            cooling: Some([1, 1]),
            overlay: Mode::Balanced.guid(),
            scheme: Mode::Balanced.guid(),
            ac: 2,
            dc: 0,
            hz: 144,
        };
        let restored: Original =
            serde_json::from_slice(&serde_json::to_vec(&original).unwrap()).unwrap();
        assert_eq!((restored.ac, restored.dc, restored.hz), (2, 0, 144));
    }
}
