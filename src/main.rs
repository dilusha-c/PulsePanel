#![windows_subsystem = "windows"]
mod icon;
mod dashboard;
mod battery;
mod performance;
#[cfg(windows)] mod tray;
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap,VecDeque}, fs, io::{BufRead, BufReader}, process::{Child,Command,Stdio}, sync::{Arc,Mutex}, time::{Duration, Instant}};
use sysinfo::{Components, System};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Layout { #[default] Compact, Cards, Telemetry, Nvidia, Pinned, Classic }
impl Layout {
    fn name(self)->&'static str { match self { Self::Compact=>"Compact", Self::Cards=>"Dashboard", Self::Telemetry=>"Telemetry rows", Self::Nvidia=>"NVIDIA strip", Self::Pinned=>"Pinned", Self::Classic=>"Classic" } }
    fn description(self)->&'static str { match self { Self::Compact=>"Small list inspired by NVIDIA's statistics overlay", Self::Cards=>"Two-column dashboard inspired by AMD metrics", Self::Telemetry=>"CPU, RAM/FPS, GPU, and fan rows with values only", Self::Nvidia=>"Wide CPU | GPU | RAM | fans strip", Self::Pinned=>"Readable widget inspired by Xbox Game Bar", Self::Classic=>"Dense telemetry inspired by Afterburner" } }
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
enum WidgetTheme { #[default] Dark, Light, Clear }
impl WidgetTheme { fn name(self)->&'static str { match self {Self::Dark=>"Dark",Self::Light=>"Light",Self::Clear=>"Clear"} } }
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
enum OverlaySize { ExtraSmall, #[default] Small, Large, ExtraLarge }
impl OverlaySize {
    fn name(self)->&'static str { match self { Self::ExtraSmall=>"Extra small", Self::Small=>"Small", Self::Large=>"Large", Self::ExtraLarge=>"Extra large" } }
    fn width(self)->f32 { match self { Self::ExtraSmall=>230.0, Self::Small=>290.0, Self::Large=>380.0, Self::ExtraLarge=>500.0 } }
    fn scale(self)->f32 { match self { Self::ExtraSmall=>0.82, Self::Small=>1.0, Self::Large=>1.2, Self::ExtraLarge=>1.45 } }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Overview, Overlay, Metrics, Sources, Performance, Battery }

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    cpu_usage: bool, cpu_frequency: bool, cpu_temperature: bool,
    clocks_fixed: bool,
    memory: bool, gpu_usage: bool, gpu_memory: bool, gpu_temperature: bool,
    gpu_frequency: bool, gpu_fan: bool, fans: bool, cpu_power: bool, gpu_power: bool,
    overlay: bool, widget: bool, show_taskbar: bool, fps: bool, fps_process: String, opacity: f32, refresh_ms: u64,
    layout: Layout, widget_layout: Layout, widget_theme: WidgetTheme, overlay_size: OverlaySize, accent: u8,
    overlay_position: Option<[f32;2]>,
    performance:performance::Config,
}
impl Default for Settings {
    fn default() -> Self { Self { clocks_fixed:false, cpu_usage:true, cpu_frequency:true, cpu_temperature:true,
        memory:true, gpu_usage:true, gpu_memory:true, gpu_temperature:true,
        gpu_frequency:true, gpu_fan:true, fans:true, overlay:true, widget:false,
        opacity:0.82, refresh_ms:2000, cpu_power:true, gpu_power:true, fps:true, fps_process:String::new(),
        layout:Layout::Compact, widget_layout:Layout::Compact, widget_theme:WidgetTheme::Dark, show_taskbar:false, overlay_position:None, performance:performance::Config::default(), overlay_size:OverlaySize::Small, accent:0 } }
}
struct FpsSample { intervals:VecDeque<f64>, last:Instant }
struct App {
    performance:performance::Runtime, gpu_paused:bool, profile_notice:String,
    system: System, components: Components, settings: Settings, last: Instant,
    gpu: Vec<String>, fans: Vec<String>, cpu_watts: Option<String>, cpu_temp: Option<String>,
    embedded: Arc<Mutex<Vec<serde_json::Value>>>, embedded_child: Option<Child>, fps_data: Arc<Mutex<HashMap<String,FpsSample>>>, fps_child: Option<Child>, fps_failed: bool, page: Page,
}
impl App {
    fn load() -> Settings {
        if let Some(bytes)=std::env::var_os("APPDATA").and_then(|d| fs::read(std::path::PathBuf::from(d).join("RustyMonitor/settings.json")).ok()) {
            if let Ok(value)=serde_json::from_slice::<serde_json::Value>(&bytes) {
                if let Ok(mut settings)=serde_json::from_value::<Settings>(value.clone()) {
                    if value.get("fps_process").is_none() { settings.fps=true; }
                    if settings.opacity.abs()<f32::EPSILON { settings.opacity=0.82; }
                    return settings;
                }
            }
        }
        Settings::default()
    }
    fn save_settings(&self) {
        if let Some(d)=std::env::var_os("APPDATA") {
            let p=std::path::PathBuf::from(d).join("RustyMonitor");
            if fs::create_dir_all(&p).is_ok() { if let Ok(bytes)=serde_json::to_vec_pretty(&self.settings) { let _=fs::write(p.join("settings.json"),bytes); } }
        }
    }
    fn refresh(&mut self) {
        if self.settings.cpu_usage || self.settings.cpu_frequency { self.system.refresh_cpu_all(); }
        if self.settings.memory { self.system.refresh_memory(); }
        if self.settings.cpu_temperature { self.components.refresh(true); }
        self.gpu.clear();
        self.fans.clear(); self.cpu_watts=None; self.cpu_temp=None;
        let embedded=self.embedded.lock().ok().map(|s|s.clone()).unwrap_or_default();
        for sensor in &embedded { self.collect_embedded(sensor); }
    }
    fn collect_embedded(&mut self, sensor:&serde_json::Value) {
        let hardware=sensor["hardware"].as_str().unwrap_or("").to_ascii_lowercase();
        let kind=sensor["type"].as_str().unwrap_or("");
        let name=sensor["name"].as_str().unwrap_or("");
        let lower=name.to_ascii_lowercase();
        let Some(value)=sensor["value"].as_f64() else {return};
        if hardware.contains("cpu") {
            if kind=="Temperature" && (lower.contains("package") || lower.contains("core average") || lower.contains("tctl/tdie")) {
                self.cpu_temp=Some(format!("CPU temperature: {value:.1} C"));
            }
            if kind=="Power" && lower.contains("package") && value>0.0 { self.cpu_watts=Some(format!("CPU package power: {value:.1} W")); }
        }
        if hardware.starts_with("gpu") {
            if kind=="Load" && lower=="gpu core" && self.settings.gpu_usage { self.gpu.push(format!("GPU usage: {value:.0}%")); }
            if kind=="SmallData" && lower=="gpu memory used" && self.settings.gpu_memory { self.gpu.push(format!("GPU memory: {value:.0} MiB")); }
            if kind=="SmallData" && lower=="gpu memory total" && self.settings.gpu_memory { self.gpu.push(format!("GPU memory total: {value:.0} MiB")); }
            if kind=="Temperature" && lower=="gpu core" && self.settings.gpu_temperature { self.gpu.push(format!("GPU temperature: {value:.1} C")); }
            if kind=="Clock" && (lower=="gpu core" || lower=="graphics" || lower=="gpu graphics") && self.settings.gpu_frequency { self.gpu.push(format!("GPU clock: {value:.0} MHz")); }
            if kind=="Power" && (lower=="gpu package" || lower=="gpu board") && self.settings.gpu_power { self.gpu.push(format!("GPU power: {value:.1} W")); }
            if kind=="Fan" && self.settings.gpu_fan { self.gpu.push(format!("GPU fan: {value:.0} RPM")); }
        }
        if kind=="Fan" { self.fans.push(format!("{name}: {value:.0} RPM")); }
    }
    fn start_embedded(refresh_ms:u64,no_gpu:bool)->(Arc<Mutex<Vec<serde_json::Value>>>,Option<Child>) {
        let values=Arc::new(Mutex::new(Vec::new()));
        let path=std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("SensorHelper.exe")))
            .filter(|p|p.exists()).unwrap_or_else(||std::path::PathBuf::from("sensor-helper-dist/SensorHelper.exe"));
        let mut command=Command::new(path);
        command.arg(refresh_ms.max(1000).to_string());
        if no_gpu {command.arg("--no-gpu");}
        command.stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        if let Ok(mut child)=command.spawn() {
            if let Some(stdout)=child.stdout.take() { let shared=values.clone(); std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if let Ok(parsed)=serde_json::from_str::<Vec<serde_json::Value>>(&line) {
                        if let Ok(mut current)=shared.lock() { *current=parsed; }
                    }
                }
            }); }
            return (values,Some(child));
        }
        (values,None)
    }
    fn start_fps(shared:Arc<Mutex<HashMap<String,FpsSample>>>)->Option<Child> {
        let path=std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("PresentMon.exe")))
            .filter(|p|p.exists()).unwrap_or_else(||std::path::PathBuf::from("third-party/PresentMon.exe"));
        let mut command=Command::new(path);
        command.args(["--output_stdout","--no_console_stats","--exclude","pulse-panel.exe","--exclude","dwm.exe","--session_name"])
            .arg(format!("RustyMonitor-{}",std::process::id())).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)] { use std::os::windows::process::CommandExt; command.creation_flags(0x08000000); }
        let mut child=command.spawn().ok()?;
        let stdout=child.stdout.take()?;
        std::thread::spawn(move || {
            let mut app_index=None; let mut frame_index=None;
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.starts_with("Application,") || line.starts_with("\"Application\",") {
                    let columns:Vec<_>=line.split(',').map(|s|s.trim_matches('"')).collect();
                    app_index=columns.iter().position(|s|*s=="Application");
                    frame_index=columns.iter().position(|s|*s=="MsBetweenPresents");
                    continue;
                }
                let (Some(app),Some(frame))=(app_index,frame_index) else {continue};
                let columns:Vec<_>=line.split(',').collect();
                let (Some(name),Some(ms))=(columns.get(app),columns.get(frame)) else {continue};
                let Ok(ms)=ms.trim().parse::<f64>() else {continue};
                if !(0.5..=1000.0).contains(&ms) {continue}
                let name=name.trim_matches('"').to_owned();
                if let Ok(mut data)=shared.lock() {
                    let sample=data.entry(name).or_insert_with(||FpsSample{intervals:VecDeque::with_capacity(120),last:Instant::now()});
                    sample.intervals.push_back(ms); if sample.intervals.len()>120 {sample.intervals.pop_front();} sample.last=Instant::now();
                }
            }
        });
        Some(child)
    }
    fn current_fps(&self)->Option<(String,f64)> {
        let data=self.fps_data.lock().ok()?;
        data.iter().filter(|(name,sample)|sample.last.elapsed()<Duration::from_secs(3) && sample.intervals.len()>=5 &&
            (self.settings.fps_process.is_empty() || name.eq_ignore_ascii_case(&self.settings.fps_process)))
            .filter_map(|(name,sample)| {
                let mean=sample.intervals.iter().sum::<f64>()/sample.intervals.len() as f64;
                (mean>0.0).then_some((name.clone(),1000.0/mean,sample.last))
            }).max_by_key(|(_,_,last)|*last).map(|(name,fps,_)|(name,fps))
    }
    fn readings(&self)->Vec<String> {
        let mut rows=Vec::new();
        if self.settings.cpu_usage { rows.push(format!("CPU usage: {:.1}%",self.system.global_cpu_usage())); }
        if self.settings.cpu_frequency {
            let clocks:Vec<_>=self.system.cpus().iter().map(|cpu|cpu.frequency()).filter(|v|*v>0).collect();
            rows.push(if clocks.is_empty(){"CPU clock: N/A".into()}else{format!("CPU clock: {} MHz",clocks.iter().sum::<u64>()/clocks.len() as u64)});
        }
        if self.settings.cpu_temperature {
            let temps:Vec<_>=self.components.iter().filter(|c| c.label().to_ascii_lowercase().contains("cpu") || c.label().to_ascii_lowercase().contains("package"))
                .filter_map(|c| c.temperature().map(|t|format!("{}: {:.1} C",c.label(),t))).collect();
            if let Some(temp)=&self.cpu_temp { rows.push(temp.clone()); } else { rows.extend(temps); }
        }
        if self.settings.memory { let total=self.system.total_memory(); let used=self.system.used_memory();
            rows.push(format!("Memory: {:.1} / {:.1} GiB ({:.0}%)",used as f64/1073741824.0,total as f64/1073741824.0,if total>0 {used as f64*100.0/total as f64} else {0.0})); }
        if self.settings.fps { if let Some((name,fps))=self.current_fps() { rows.push(format!("FPS ({name}): {fps:.0}")); } else { rows.push("FPS: N/A".into()); } }
        if self.settings.cpu_power { if let Some(power)=&self.cpu_watts { rows.push(power.clone()); } }
        if self.settings.gpu_usage || self.settings.gpu_memory || self.settings.gpu_temperature || self.settings.gpu_frequency || self.settings.gpu_fan || self.settings.gpu_power {
            if !self.gpu_paused {rows.extend(self.gpu.iter().cloned());}
        }
        if !self.gpu_paused && self.settings.gpu_frequency && !rows.iter().any(|r|r.starts_with("GPU clock: ")) {rows.push("GPU clock: N/A".into());}
        if self.settings.fans { rows.extend(self.fans.iter().cloned()); }
        rows
    }
    fn accent(index:u8)->egui::Color32 { match index { 1=>egui::Color32::from_rgb(115,185,255), 2=>egui::Color32::from_rgb(255,173,92), 3=>egui::Color32::from_rgb(195,150,255), _=>egui::Color32::from_rgb(100,225,177) } }
    fn cards(rows:&[String])->Vec<(String,String)> {
        let value=|key:&str| rows.iter().find_map(|row| row.strip_prefix(key).map(str::to_owned));
        let mut cards=Vec::new();
        for (title,keys) in [
            ("CPU usage · clock",["CPU usage: ","CPU clock: "]),
            ("CPU temp · power",["CPU temperature: ","CPU package power: "]),
            ("GPU usage · temp",["GPU usage: ","GPU temperature: "]),
            ("GPU clock · power",["GPU clock: ","GPU power: "]),
        ] {
            let parts:Vec<_>=keys.iter().filter_map(|key|value(key)).collect();
            if !parts.is_empty() { cards.push((title.into(),parts.join("  ·  "))); }
        }
        if let Some(memory)=value("Memory: ") { cards.push(("Memory".into(),memory)); }
        if let Some(memory)=value("GPU memory: ") {
            let total=value("GPU memory total: ");
            let number=|s:&str|s.split_whitespace().next().and_then(|n|n.parse::<f64>().ok());
            let percent=total.as_deref().and_then(number).zip(number(&memory))
                .and_then(|(total,used)|(total>0.0).then(||format!(" ({:.0}%)",used*100.0/total))).unwrap_or_default();
            cards.push(("GPU memory".into(),format!("{memory}{percent}")));
        }
        if let Some(fps)=rows.iter().find_map(|row|row.strip_prefix("FPS: ").or_else(||row.starts_with("FPS (").then(||row.split_once(": ").map(|(_,v)|v)).flatten())) { cards.push(("FPS".into(),fps.into())); }
        for row in rows { if row.to_ascii_lowercase().contains("fan") { if let Some((label,value))=row.split_once(": ") { cards.push((label.into(),value.into())); } } }
        cards
    }
    fn telemetry_rows(rows:&[String])->Vec<(String,String)> {
        let value=|key:&str| rows.iter().find_map(|row|row.strip_prefix(key).map(str::to_owned));
        let mut lines=Vec::new();
        let cpu=["CPU usage: ","CPU clock: ","CPU temperature: ","CPU package power: "]
            .iter().filter_map(|key|value(key)).collect::<Vec<_>>();
        if !cpu.is_empty() { lines.push(("CPU".into(),cpu.join("  |  "))); }
        let ram=value("Memory: ");
        let fps=rows.iter().find_map(|row|row.starts_with("FPS").then(||row.split_once(": ").map(|(_,v)|v.to_owned())).flatten());
        if ram.is_some() || fps.is_some() {
            let mut parts=Vec::new();
            if let Some(ram)=ram { parts.push(ram); }
            if let Some(fps)=fps { parts.push(format!("FPS {fps}")); }
            lines.push(("RAM".into(),parts.join("  |  ")));
        }
        let mut gpu=["GPU usage: ","GPU memory: ","GPU temperature: ","GPU clock: ","GPU power: "]
            .iter().filter_map(|key|value(key)).collect::<Vec<_>>();
        if let (Some(used),Some(total))=(value("GPU memory: "),value("GPU memory total: ")) {
            let number=|s:&str|s.split_whitespace().next().and_then(|s|s.parse::<f64>().ok());
            if let (Some(used),Some(total))=(number(&used),number(&total)) { if total>0.0 { gpu.push(format!("{:.0}% VRAM",used*100.0/total)); } }
        }
        if !gpu.is_empty() { lines.push(("GPU".into(),gpu.join("  |  "))); }
        let fans=rows.iter().filter(|row|row.to_ascii_lowercase().contains("fan"))
            .filter_map(|row|row.split_once(": ").map(|(name,value)|format!("{name} {value}"))).collect::<Vec<_>>();
        if !fans.is_empty() { lines.push(("Fans".into(),fans.join("  |  "))); }
        lines
    }
    fn nvidia_sections(rows:&[String])->Vec<(String,String)> {
        let value=|key:&str| rows.iter().find_map(|row|row.strip_prefix(key).map(str::to_owned));
        let fans=rows.iter().filter(|row|row.to_ascii_lowercase().contains("fan"))
            .filter_map(|row|row.split_once(": ").map(|(name,value)|(name.to_owned(),value.to_owned()))).collect::<Vec<_>>();
        let mut sections=Vec::new();
        let cpu=["CPU usage: ","CPU clock: ","CPU temperature: ","CPU package power: "]
            .iter().filter_map(|key|value(key)).collect::<Vec<_>>();
        if !cpu.is_empty() { sections.push(("CPU".into(),cpu.join("  "))); }
        let mut gpu=["GPU usage: ","GPU clock: ","GPU temperature: ","GPU power: "]
            .iter().filter_map(|key|value(key)).collect::<Vec<_>>();
        if gpu.iter().any(|v|v=="OFF") {gpu=vec!["OFF".into()];}
        if let (Some(used),Some(total))=(value("GPU memory: "),value("GPU memory total: ")) {
            let number=|s:&str|s.split_whitespace().next().and_then(|n|n.parse::<f64>().ok());
            if let (Some(used),Some(total))=(number(&used),number(&total)) {
                if total>0.0 {gpu.push(format!("{:.0}% VRAM",used*100.0/total));}
            }
        }
        if !gpu.is_empty() { sections.push(("GPU".into(),gpu.join("  "))); }
        let fps=rows.iter().find_map(|row|row.starts_with("FPS").then(||row.split_once(": ").map(|(_,v)|v.to_owned())).flatten()).unwrap_or_else(||"N/A".into());
        if let Some(ram)=value("Memory: ") { sections.push(("RAM".into(),format!("{ram}  FPS {fps}"))); }
        else { sections.push(("RAM".into(),format!("N/A  FPS {fps}"))); }
        if !fans.is_empty() { sections.push(("Fans".into(),fans.iter().map(|(name,value)|format!("{name} {value}")).collect::<Vec<_>>().join("  "))); }
        sections
    }
    fn overlay_dimensions(settings:&Settings, layout:Layout, rows:&[String])->[f32;2] {
        let width=match layout {Layout::Nvidia=>settings.overlay_size.width()*2.4,Layout::Cards=>(settings.overlay_size.width()*1.25).max(300.0),_=>settings.overlay_size.width()};
        let scale=settings.overlay_size.scale();
        let count=rows.len().max(1);
        let content_height=match layout {
            Layout::Compact=>count as f32*21.0*scale,
            Layout::Cards=>Self::cards(rows).len().max(1).div_ceil(2) as f32*70.0*scale,
            Layout::Telemetry=>Self::telemetry_rows(rows).len().max(1) as f32*45.0*scale,
            Layout::Nvidia=>94.0*scale,
            Layout::Pinned=>count as f32*31.0*scale,
            Layout::Classic=>count as f32*21.0*scale,
        };
        [width,(content_height+20.0).ceil()]
    }
    fn panel(ui:&mut egui::Ui, rows:&[String], layout:Layout, accent:egui::Color32, scale:f32, opacity:f32, label_color:egui::Color32) {
        let size=14.0*scale;
        if rows.is_empty() { ui.label("No readings available. Choose metrics in Settings."); return; }
        match layout {
            Layout::Compact => { for row in rows {
                let (label,value)=row.split_once(": ").unwrap_or(("",row));
                ui.horizontal(|ui| { ui.label(egui::RichText::new(label).size(size).color(label_color));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui| { ui.label(egui::RichText::new(value).size(size).strong().color(accent)); }); });
            } }
            Layout::Cards => { for pair in Self::cards(rows).chunks(2) { ui.columns(2,|columns| { for (column,(label,value)) in columns.iter_mut().zip(pair) {
                egui::Frame::group(column.style()).fill(egui::Color32::from_rgba_unmultiplied(35,39,48,(opacity.clamp(0.0,1.0)*255.0) as u8)).show(column,|ui| {
                    ui.set_min_height(40.0*scale);
                    ui.add(egui::Label::new(egui::RichText::new(label).size(size*0.80).color(label_color)).wrap());
                    ui.add(egui::Label::new(egui::RichText::new(value).size(size*1.05).strong().color(accent)).wrap());
                });
            } }); ui.add_space(4.0); } }
            Layout::Telemetry => { for (label,value) in Self::telemetry_rows(rows) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(format!("{label}:")).size(size).strong().color(label_color));
                    ui.label(egui::RichText::new(value).size(size).strong().color(accent));
                });
                ui.separator();
            } }
            Layout::Nvidia => {
                let sections=Self::nvidia_sections(rows);
                let (main,fan)=sections.iter().partition::<Vec<_>,_>(|(label,_)|label!="Fans");
                ui.horizontal(|ui| { for (index,(label,value)) in main.iter().enumerate() {
                    if index>0 { ui.label(egui::RichText::new("|").size(size).color(egui::Color32::GRAY)); }
                    ui.label(egui::RichText::new(format!("{label}:")).size(size).strong().color(label_color));
                    ui.label(egui::RichText::new(value).size(size).strong().color(accent));
                } });
                if let Some((label,value))=fan.first() { ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("{label}:")).size(size).strong().color(label_color));
                    ui.label(egui::RichText::new(value).size(size).strong().color(accent));
                }); }
            }
            Layout::Pinned => { for row in rows { ui.label(egui::RichText::new(row).size(size*1.05).color(label_color)); ui.separator(); } }
            Layout::Classic => { for row in rows { ui.label(egui::RichText::new(row).monospace().size(size*0.93).color(accent)); } }
        }
    }
    fn metric_checkboxes(ui:&mut egui::Ui,s:&mut Settings)->bool {
        let mut changed=false;
        ui.heading("CPU & memory");
        for (value,label) in [(&mut s.cpu_usage,"Usage"),(&mut s.cpu_frequency,"Clock"),(&mut s.cpu_temperature,"Temperature"),(&mut s.cpu_power,"Package power"),(&mut s.memory,"System memory")] { changed|=ui.checkbox(value,label).changed(); }
        ui.add_space(10.0); ui.heading("GPU");
        for (value,label) in [(&mut s.gpu_usage,"Usage"),(&mut s.gpu_memory,"Memory"),(&mut s.gpu_temperature,"Temperature"),(&mut s.gpu_frequency,"Clock"),(&mut s.gpu_power,"Power"),(&mut s.gpu_fan,"Fan speed")] { changed|=ui.checkbox(value,label).changed(); }
        ui.add_space(10.0); ui.heading("Other");
        changed|=ui.checkbox(&mut s.fans,"All available fans").changed();
        changed|=ui.checkbox(&mut s.fps,"Game FPS").changed();
        changed
    }
}
impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] { [0.0,0.0,0.0,0.0] }
    fn update(&mut self, ctx:&egui::Context, _frame:&mut eframe::Frame) {
        #[cfg(windows)] {
            tray::initialize(ctx);
            static INITIAL_VISIBILITY:std::sync::Once=std::sync::Once::new();
            INITIAL_VISIBILITY.call_once(||{if std::env::args().any(|a|a=="--tray"){tray::hide_main_window();}});
            tray::children(self.fps_child.iter().chain(self.embedded_child.iter()).map(|child|child.id()).collect());
            ctx.request_repaint_after(Duration::from_millis(250));
            if ctx.input(|i|i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                tray::hide_main_window();
            }
            match tray::command() {
                1=>{ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);},
                2=>{self.settings.overlay=!self.settings.overlay;self.save_settings();},
                8=>{
                    let next=match self.performance.current_mode(&self.settings.performance){performance::Mode::Efficiency=>performance::Mode::Balanced,performance::Mode::Balanced=>performance::Mode::Performance,performance::Mode::Performance=>performance::Mode::Efficiency};
                    self.performance.set_current_mode(&mut self.settings.performance,next);self.save_settings();
                    ctx.data_mut(|d|d.insert_temp(egui::Id::new("mode_popup"),(next,Instant::now())));
                },
                command @ 4..=6=>{
                    let mode=match command {4=>performance::Mode::Efficiency,5=>performance::Mode::Balanced,_=>performance::Mode::Performance};
                    self.performance.set_current_mode(&mut self.settings.performance,mode);self.save_settings();
                },
                3=>{
                    tray::shutdown();
                    if let Some(mut child)=self.fps_child.take() {let _=child.kill();let _=child.wait();}
                    if let Some(mut child)=self.embedded_child.take() {let _=child.kill();let _=child.wait();}
                    std::process::exit(0);
                },
                _=>{}
            }
        }
        self.performance.tick(&self.settings.performance);
        if self.profile_notice!=self.performance.status {
            self.profile_notice=self.performance.status.clone();
            if self.settings.performance.notify {tray::notify(&self.profile_notice);}
            // Re-enumerate sensors after Windows has finished enabling the GPU.
            if !self.performance.efficiency && self.profile_notice.contains("NVIDIA enabled verified") {
                if let Some(mut child)=self.embedded_child.take(){let _=child.kill();let _=child.wait();}
                (self.embedded,self.embedded_child)=Self::start_embedded(self.settings.refresh_ms,false);
            }
        }
        if self.gpu_paused!=self.performance.efficiency {
            self.gpu_paused=self.performance.efficiency;
            if let Some(mut child)=self.embedded_child.take(){let _=child.kill();let _=child.wait();}
            (self.embedded,self.embedded_child)=Self::start_embedded(self.settings.refresh_ms,self.gpu_paused);
            self.gpu.clear();
        }
        if let Some(child)=self.fps_child.as_mut() { if child.try_wait().ok().flatten().is_some() {self.fps_child=None; self.fps_failed=true;} }
        if self.settings.fps && self.fps_child.is_none() && !self.fps_failed { self.fps_child=Self::start_fps(self.fps_data.clone()); if self.fps_child.is_none(){self.fps_failed=true;} }
        if !self.settings.fps { if let Some(mut child)=self.fps_child.take() { let _=child.kill(); let _=child.wait(); } self.fps_failed=false; }
        if self.last.elapsed()>=Duration::from_millis(self.settings.refresh_ms) { self.refresh(); self.last=Instant::now(); }
        ctx.request_repaint_after(Duration::from_millis(self.settings.refresh_ms));
        let rows=self.readings();
        let mut widget_rows=rows.clone();
        widget_rows.push(self.performance.battery_label());
        self.performance.gpu_status=self.gpu.iter().find(|row|row.starts_with("GPU usage: "))
            .map(|load|format!("{load} - monitored; GPU sleep is unconfirmed"))
            .unwrap_or_else(||"GPU activity unavailable; GPU sleep is unconfirmed".into());
        dashboard::theme(ctx);
        egui::SidePanel::left("navigation").resizable(false).exact_width(146.0).show(ctx,|ui| {
            ui.add_space(16.0); ui.label(egui::RichText::new("PulsePanel").size(21.0).strong().color(Self::accent(self.settings.accent)));
            ui.label(egui::RichText::new("PERFORMANCE").size(12.0).strong()); ui.add_space(24.0);
            for (page,label) in [(Page::Overview,"Dashboard"),(Page::Performance,"Power & battery"),(Page::Battery,"Battery & devices"),(Page::Overlay,"Overlay studio"),(Page::Metrics,"Metric selection"),(Page::Sources,"Sensors & FPS")] {
                if ui.selectable_label(self.page==page,label).clicked() {self.page=page;}
                ui.add_space(5.0);
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT),|ui| { ui.label("Live hardware readings"); });
        });
        egui::CentralPanel::default().show(ctx,|ui| {
            egui::ScrollArea::vertical().show(ui,|ui| {
                ui.add_space(10.0);
                let accent=Self::accent(self.settings.accent);
                match self.page {
                    Page::Battery=>battery::show(ui),
                    Page::Performance=>{if self.performance.ui(ui,&mut self.settings.performance){self.save_settings();}},
                    Page::Overview => {
                        dashboard::show(ui,&rows,&self.performance.source,&self.performance.status,self.performance.efficiency);
                        ui.add_space(14.0);
                        if ui.button("Customize overlay").clicked(){self.page=Page::Overlay;}
                    }
                    Page::Overlay => {
                        tray::shortcut_ui(ui);
                        ui.heading("Overlay"); ui.label("Choose a layout, then fine tune its appearance."); ui.add_space(12.0);
                        let mut changed=false;
                        ui.horizontal(|ui| { changed|=ui.checkbox(&mut self.settings.overlay,"Show overlay").changed(); changed|=ui.checkbox(&mut self.settings.widget,"Show desktop widget").changed(); });
                        changed|=ui.checkbox(&mut self.settings.show_taskbar,"Show overlay and widget in Windows taskbar").changed();
                        ui.add_space(12.0); ui.label(egui::RichText::new("LAYOUT").strong().color(accent));
                        ui.horizontal_wrapped(|ui| { for layout in [Layout::Compact,Layout::Cards,Layout::Telemetry,Layout::Nvidia,Layout::Pinned,Layout::Classic] {
                            if ui.selectable_label(self.settings.layout==layout,layout.name()).on_hover_text(layout.description()).clicked() {self.settings.layout=layout; changed=true;}
                        } });
                        ui.label(self.settings.layout.description()); ui.add_space(12.0);
                        ui.label(egui::RichText::new("APPEARANCE").strong().color(accent));
                        ui.horizontal(|ui| { ui.label("Accent"); for (index,name) in [(0,"Mint"),(1,"Blue"),(2,"Amber"),(3,"Violet")] {
                            if ui.selectable_label(self.settings.accent==index,name).clicked(){self.settings.accent=index;changed=true;}
                        } });
                        ui.horizontal(|ui| {
                            let slider=egui::Slider::new(&mut self.settings.opacity,0.0..=1.0)
                                .text("Background opacity")
                                .custom_formatter(|value,_| format!("{:.0}%",value*100.0));
                            changed|=ui.add(slider).changed();
                            if ui.selectable_label(self.settings.opacity<=0.001,"Transparent").clicked() {
                                self.settings.opacity=0.0; changed=true;
                            }
                        });
                        ui.add_space(8.0); ui.label(egui::RichText::new("SIZE").strong().color(accent));
                        ui.horizontal_wrapped(|ui| { for size in [OverlaySize::ExtraSmall,OverlaySize::Small,OverlaySize::Large,OverlaySize::ExtraLarge] {
                            if ui.selectable_label(self.settings.overlay_size==size,size.name()).clicked() {self.settings.overlay_size=size;changed=true;}
                        } });
                        let dimensions=Self::overlay_dimensions(&self.settings,self.settings.layout,&rows);
                        ui.label(format!("Automatically fits {} readings • {:.0} × {:.0} px",rows.len(),dimensions[0],dimensions[1]));
                        ui.label("Drag the overlay to place it on screen."); ui.add_space(12.0);
                        ui.label(egui::RichText::new("DESKTOP WIDGET").strong().color(accent));
                        ui.label("Widget layout");
                        ui.horizontal_wrapped(|ui| { for layout in [Layout::Compact,Layout::Cards,Layout::Telemetry,Layout::Nvidia,Layout::Pinned,Layout::Classic] {
                            if ui.selectable_label(self.settings.widget_layout==layout,layout.name()).clicked() {self.settings.widget_layout=layout;changed=true;}
                        } });
                        ui.label("Widget theme");
                        ui.horizontal(|ui| { for theme in [WidgetTheme::Dark,WidgetTheme::Light,WidgetTheme::Clear] {
                            if ui.selectable_label(self.settings.widget_theme==theme,theme.name()).clicked() {self.settings.widget_theme=theme;changed=true;}
                        } });
                        ui.add_space(12.0);
                        ui.label(egui::RichText::new("PREVIEW").strong().color(accent));
                        let preview_width=dimensions[0].min((ui.available_width()-20.0).max(100.0));
                        ui.allocate_ui(egui::vec2(preview_width,0.0),|ui| {
                            egui::Frame::group(ui.style()).fill(egui::Color32::from_black_alpha((self.settings.opacity.clamp(0.0,1.0)*255.0) as u8)).show(ui,|ui| {
                                ui.set_max_width(preview_width-16.0);
                                Self::panel(ui,&rows,self.settings.layout,accent,self.settings.overlay_size.scale(),self.settings.opacity,egui::Color32::LIGHT_GRAY);
                            });
                        });
                        if changed {self.save_settings();}
                    }
                    Page::Metrics => {
                        ui.heading("Choose metrics"); ui.label("Only selected and available readings appear in the overlay."); ui.add_space(12.0);
                        if Self::metric_checkboxes(ui,&mut self.settings){self.save_settings();}
                    }
                    Page::Sources => {
                        ui.heading("Data sources"); ui.label("Hardware sensors run inside PulsePanel's bundled reader.");
                        ui.label("CPU temperature and power require administrator access to the PawnIO driver. Launch with run.ps1.");
                        ui.add_space(12.0); ui.label("Game FPS capture starts automatically when FPS is selected in Metrics.");
                        ui.label(if self.fps_failed {"FPS capture could not start. Launch with run.ps1 as administrator."} else if self.fps_child.is_some() {"FPS capture is running"} else {"FPS capture is stopped"});
                        let mut names:Vec<_>=self.fps_data.lock().ok().map(|data|data.keys().cloned().collect()).unwrap_or_default();
                        names.sort();
                        let previous=self.settings.fps_process.clone();
                        egui::ComboBox::from_label("Game process").selected_text(if self.settings.fps_process.is_empty(){"Auto detect"}else{&self.settings.fps_process}).show_ui(ui,|ui| {
                            ui.selectable_value(&mut self.settings.fps_process,String::new(),"Auto detect");
                            for name in names { ui.selectable_value(&mut self.settings.fps_process,name.clone(),name); }
                        });
                        if self.settings.fps_process!=previous {self.save_settings();}
                        ui.add_space(12.0); ui.label("Refresh interval");
                        if ui.add(egui::Slider::new(&mut self.settings.refresh_ms,1000..=5000).text("ms")).changed(){self.save_settings();}
                        ui.label("Restart PulsePanel to apply the new sensor interval.");
                    }
                }
            });
        });
        #[cfg(windows)] {
            if !self.settings.overlay { hide_overlay_background(); }
            if let Some(position)=overlay_saved_position() {
                if self.settings.overlay_position!=Some(position) {self.settings.overlay_position=Some(position);self.save_settings();}
            }
        }
        if let Some((mode,shown))=ctx.data(|d|d.get_temp::<(performance::Mode,Instant)>(egui::Id::new("mode_popup"))) {
            if shown.elapsed()<Duration::from_secs(3) {
                let screen=ctx.input(|i|i.viewport().monitor_size).unwrap_or(egui::vec2(1280.0,720.0));
                let title=match mode{performance::Mode::Efficiency=>"Efficiency",performance::Mode::Balanced=>"Balanced",performance::Mode::Performance=>"Performance"};
                ctx.show_viewport_immediate(egui::ViewportId::from_hash_of("mode_toast"),egui::ViewportBuilder::default().with_title("PulsePanel mode").with_inner_size([330.0,100.0]).with_position([(screen.x-330.0)/2.0,screen.y-160.0]).with_decorations(false).with_resizable(false).with_taskbar(false).with_always_on_top(),move|ctx,_|{
                    egui::CentralPanel::default().frame(egui::Frame::NONE.fill(egui::Color32::from_rgb(15,22,32)).inner_margin(16.0)).show(ctx,|ui|{
                        ui.horizontal(|ui|{
                            let (rect,_)=ui.allocate_exact_size(egui::vec2(54.0,54.0),egui::Sense::hover());
                            let color=egui::Color32::from_rgb(83,225,184);
                            icon::mode(ui.painter(),rect,mode);
                            ui.vertical(|ui|{ui.label(egui::RichText::new(title).size(23.0).strong().color(color));ui.label("Requested · Ctrl+Q to switch");});
                        });
                    });
                    ctx.request_repaint_after(Duration::from_millis(100));
                });
            }else{ctx.data_mut(|d|{d.remove::<(performance::Mode,Instant)>(egui::Id::new("mode_popup"));});}
        }
        for (enabled,id,title) in [(self.settings.overlay,"overlay","Performance overlay"),(self.settings.widget,"widget","Desktop widget")] {
            if enabled {
                let layout=if id=="overlay" {self.settings.layout} else {self.settings.widget_layout};
                let viewport_rows=if id=="widget" {&widget_rows} else {&rows};
                let dimensions=Self::overlay_dimensions(&self.settings,layout,viewport_rows);
                let rows=viewport_rows.clone(); let accent=Self::accent(self.settings.accent); let scale=self.settings.overlay_size.scale(); let opacity=self.settings.opacity; let widget_theme=self.settings.widget_theme;
                let mut builder=egui::ViewportBuilder::default().with_title(title).with_inner_size(dimensions);
                builder=builder.with_taskbar(self.settings.show_taskbar);
                if id=="overlay" {if let Some(position)=self.settings.overlay_position {builder=builder.with_position(position);}}
                let alpha=(self.settings.opacity*255.0) as u8;
                if id=="overlay" { builder=builder.with_always_on_top().with_transparent(true).with_decorations(false)
                    .with_inner_size(dimensions); }
                ctx.show_viewport_immediate(egui::ViewportId::from_hash_of(id),builder,move |ctx,_| {
                    #[cfg(windows)] if id=="overlay" { set_overlay_alpha(alpha); ctx.request_repaint_after(Duration::from_millis(250)); }
                    if id=="overlay" {
                        // Windows removes pure black from the foreground using a color key.
                        // Draw it opaque here so the renderer cannot blend it into grey.
                        let background=egui::Color32::BLACK;
                        let content=egui::Area::new(egui::Id::new("overlay_content")).fixed_pos(egui::Pos2::ZERO).movable(false).show(ctx,|ui| {
                            // The entire overlay surface is a drag handle, including blank space.
                            let drag=ui.interact(ui.max_rect(),ui.id().with("move_overlay"),egui::Sense::drag());
                            if drag.drag_started() { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
                          egui::Frame::NONE.fill(background).inner_margin(6.0).show(ui,|ui| {
                            let width=if layout==Layout::Nvidia {
                                let sections=Self::nvidia_sections(&rows);
                                let font=egui::FontId::proportional(14.0*scale);
                                let measure=|s:String|ui.painter().layout_no_wrap(s,font.clone(),egui::Color32::WHITE).size().x;
                                let main=sections.iter().filter(|(label,_)|label!="Fans").map(|(label,value)|measure(format!("{label}:  {value}"))+ui.spacing().item_spacing.x*3.0).sum::<f32>();
                                let fans=sections.iter().filter(|(label,_)|label=="Fans").map(|(label,value)|measure(format!("{label}:  {value}"))+16.0).fold(0.0f32,f32::max);
                                main.max(fans)+12.0
                            }else{dimensions[0]-12.0};
                            ui.set_width(width);
                            Self::panel(ui,&rows,layout,accent,scale,opacity,egui::Color32::LIGHT_GRAY);
                          });
                        });
                        let actual=content.response.rect.size().ceil();
                        if ctx.input(|i|i.viewport().inner_rect.map(|r|(r.size()-actual).length()>1.0).unwrap_or(true)) {
                            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(actual));
                        }
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(dimensions.into()));
                        let fill=match widget_theme {WidgetTheme::Dark=>egui::Color32::from_rgb(25,28,34),WidgetTheme::Light=>egui::Color32::from_rgb(225,230,232),WidgetTheme::Clear=>egui::Color32::TRANSPARENT};
                        let text=if widget_theme==WidgetTheme::Light {egui::Color32::BLACK} else {egui::Color32::WHITE};
                        ctx.style_mut(|style|style.visuals.override_text_color=Some(text));
                        let widget_accent=if widget_theme==WidgetTheme::Light {egui::Color32::from_rgb(0,110,85)} else {accent};
                        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(fill).inner_margin(10.0)).show(ctx,|ui| { Self::panel(ui,&rows,layout,widget_accent,scale,opacity,text); });
                    }
                });
            }
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if let Some(mut child)=self.fps_child.take() { let _=child.kill(); let _=child.wait(); }
        if let Some(mut child)=self.embedded_child.take() { let _=child.kill(); let _=child.wait(); }
    }
}
#[cfg(windows)]
fn set_overlay_alpha(alpha:u8) {
    use std::ffi::c_void;
    #[repr(C)] struct Rect {left:i32,top:i32,right:i32,bottom:i32}
    #[repr(C)] #[derive(Clone,Copy)] struct Point {x:i32,y:i32}
    #[repr(C)] struct WindowClass {style:u32,proc:Option<unsafe extern "system" fn(*mut c_void,u32,usize,isize)->isize>,class_extra:i32,window_extra:i32,instance:*mut c_void,icon:*mut c_void,cursor:*mut c_void,background:*mut c_void,menu:*const u16,name:*const u16}
    #[link(name="user32")]
    unsafe extern "system" {
        fn FindWindowW(class:*const u16,title:*const u16)->*mut c_void;
        fn GetWindowLongW(window:*mut c_void,index:i32)->i32;
        fn SetWindowLongW(window:*mut c_void,index:i32,value:i32)->i32;
        fn SetLayeredWindowAttributes(window:*mut c_void,color:u32,alpha:u8,flags:u32)->i32;
        fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,w:i32,h:i32,parent:*mut c_void,menu:*mut c_void,instance:*mut c_void,param:*mut c_void)->*mut c_void;
        fn GetWindowRect(window:*mut c_void,rect:*mut Rect)->i32;
        fn SetWindowPos(window:*mut c_void,after:*mut c_void,x:i32,y:i32,w:i32,h:i32,flags:u32)->i32;
        fn ShowWindow(window:*mut c_void,command:i32)->i32;
        fn GetAsyncKeyState(key:i32)->i16;
        fn GetCursorPos(point:*mut Point)->i32;
        fn WindowFromPoint(point:Point)->*mut c_void;
        fn RegisterClassW(class:*const WindowClass)->u16;
        fn DefWindowProcW(window:*mut c_void,message:u32,w:usize,l:isize)->isize;
    }
    #[link(name="gdi32")] unsafe extern "system" {fn GetStockObject(index:i32)->*mut c_void;}
    #[link(name="kernel32")] unsafe extern "system" {fn GetModuleHandleW(name:*const u16)->*mut c_void;}
    // A color-keyed foreground keeps text opaque. Only the separate black
    // window behind it receives the user's background alpha.
    thread_local! {static BACKGROUND:std::cell::Cell<*mut c_void>=const {std::cell::Cell::new(std::ptr::null_mut())};}
    thread_local! {static DRAG:std::cell::Cell<Option<(bool,i32,i32)>>=const {std::cell::Cell::new(None)};}
    let title:Vec<u16>="Performance overlay\0".encode_utf16().collect();
    unsafe {
        let window=FindWindowW(std::ptr::null(),title.as_ptr());
        if !window.is_null() {
            const STYLE:i32=-20; const LAYERED:i32=0x0008_0000;
            let style=GetWindowLongW(window,STYLE);
            if style & LAYERED == 0 { let _=SetWindowLongW(window,STYLE,style|LAYERED); }
            let _=SetLayeredWindowAttributes(window,0,255,0x1);
            BACKGROUND.with(|slot| {
                let mut back=slot.get();
                if back.is_null() {
                    let class:Vec<u16>="PulsePanelBlackBackdrop\0".encode_utf16().collect();
                    let back_title:Vec<u16>="RustyMonitorBackground\0".encode_utf16().collect();
                    let instance=GetModuleHandleW(std::ptr::null());
                    let definition=WindowClass {style:0,proc:Some(DefWindowProcW),class_extra:0,window_extra:0,instance,icon:std::ptr::null_mut(),cursor:std::ptr::null_mut(),background:GetStockObject(4),menu:std::ptr::null(),name:class.as_ptr()};
                    let _=RegisterClassW(&definition);
                    back=CreateWindowExW(0x0808_00A0,class.as_ptr(),back_title.as_ptr(),0x8000_0000,0,0,1,1,std::ptr::null_mut(),std::ptr::null_mut(),instance,std::ptr::null_mut());
                    slot.set(back);
                }
                if !back.is_null() {
                    let mut rect=Rect {left:0,top:0,right:0,bottom:0};
                    if GetWindowRect(window,&mut rect)!=0 {
                        DRAG.with(|drag| {
                            let down=GetAsyncKeyState(1)<0;
                            let mut point=Point{x:0,y:0};
                            let _=GetCursorPos(&mut point);
                            let previous=drag.get();
                            if !down { drag.set(None); }
                            else if let Some((active,x,y))=previous {
                                if active {
                                    let width=rect.right-rect.left; let height=rect.bottom-rect.top;
                                    rect.left=point.x-x; rect.top=point.y-y;
                                    rect.right=rect.left+width; rect.bottom=rect.top+height;
                                    let _=SetWindowPos(window,std::ptr::null_mut(),rect.left,rect.top,width,height,0x0014);
                                }
                            } else {
                                let hit=WindowFromPoint(point);
                                drag.set(Some((hit==window || hit==back,point.x-rect.left,point.y-rect.top)));
                            }
                        });
                        let _=SetLayeredWindowAttributes(back,0,alpha,0x2);
                        let _=SetWindowPos(back,window,rect.left,rect.top,rect.right-rect.left,rect.bottom-rect.top,0x0010);
                        let _=ShowWindow(back,if alpha==0 {0} else {4});
                    }
                }
            });
        }
    }
}
#[cfg(windows)]
fn hide_overlay_background() {
    #[link(name="user32")] unsafe extern "system" {
        fn FindWindowW(class:*const u16,title:*const u16)->*mut std::ffi::c_void;
        fn ShowWindow(window:*mut std::ffi::c_void,command:i32)->i32;
    }
    let title:Vec<u16>="RustyMonitorBackground\0".encode_utf16().collect();
    unsafe {let window=FindWindowW(std::ptr::null(),title.as_ptr());if !window.is_null() {ShowWindow(window,0);}}
}
#[cfg(windows)]
fn overlay_saved_position()->Option<[f32;2]> {
    #[repr(C)] struct Rect {left:i32,top:i32,right:i32,bottom:i32}
    #[link(name="user32")] unsafe extern "system" {
        fn FindWindowW(class:*const u16,title:*const u16)->*mut std::ffi::c_void;
        fn GetWindowRect(window:*mut std::ffi::c_void,rect:*mut Rect)->i32;
        fn GetAsyncKeyState(key:i32)->i16;
        fn GetDpiForWindow(window:*mut std::ffi::c_void)->u32;
    }
    let title:Vec<u16>="Performance overlay\0".encode_utf16().collect();
    unsafe {
        if GetAsyncKeyState(1)<0 {return None;}
        let window=FindWindowW(std::ptr::null(),title.as_ptr());
        let mut rect=Rect{left:0,top:0,right:0,bottom:0};
        if window.is_null() || GetWindowRect(window,&mut rect)==0 {return None;}
        // Native coordinates are physical pixels; egui positions use logical pixels.
        let scale=(GetDpiForWindow(window) as f32/96.0).max(1.0);
        Some([rect.left as f32/scale,rect.top as f32/scale])
    }
}
#[cfg(windows)]
#[link(name="shell32")]
unsafe extern "system" {
    fn IsUserAnAdmin()->i32;
    fn ShellExecuteW(window:*mut std::ffi::c_void, operation:*const u16, file:*const u16,
        parameters:*const u16, directory:*const u16, show:i32)->*mut std::ffi::c_void;
}
#[cfg(windows)]
fn is_administrator()->bool { unsafe { IsUserAnAdmin()!=0 } }
#[cfg(windows)]
fn relaunch_as_administrator()->bool {
    use std::os::windows::ffi::OsStrExt;
    let Ok(path)=std::env::current_exe() else {return false};
    let verb:Vec<u16>="runas\0".encode_utf16().collect();
    let file:Vec<u16>=path.as_os_str().encode_wide().chain(Some(0)).collect();
    let args:Vec<u16>=if std::env::args().any(|a|a=="--tray"){"--tray\0".encode_utf16().collect()}else{vec![0]};
    unsafe { (ShellExecuteW(std::ptr::null_mut(),verb.as_ptr(),file.as_ptr(),args.as_ptr(),std::ptr::null(),1) as isize)>32 }
}
fn main()->eframe::Result<()> {
    #[cfg(windows)] if !is_administrator() {
        use std::os::windows::process::CommandExt;
        // Reuse the installer-authorized elevated task on ordinary launches.
        let launched=std::process::Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; $n='PulsePanel-'+[Security.Principal.WindowsIdentity]::GetCurrent().User.Value; Start-ScheduledTask -TaskName $n"]).creation_flags(0x08000000).status().map(|s|s.success()).unwrap_or(false);
        if launched { return Ok(()); }
        if relaunch_as_administrator() { return Ok(()); }
    }
    // Startup is registered as a highest-privilege scheduled task, so it can
    // start elevated without a UAC prompt. Do not force UAC on every normal
    // window launch; users should be able to open PulsePanel freely. Profile
    // changes will report a permission error when Windows requires elevation.
    #[cfg(windows)] if !is_administrator() && std::env::args().any(|a|a=="--tray") && relaunch_as_administrator() { return Ok(()); }
    #[cfg(windows)] {
        use std::ffi::c_void;
        #[link(name="kernel32")] unsafe extern "system" {fn CreateMutexW(attributes:*const c_void,owner:i32,name:*const u16)->*mut c_void;fn GetLastError()->u32;}
        #[link(name="user32")] unsafe extern "system" {fn FindWindowW(class:*const u16,title:*const u16)->*mut c_void;fn ShowWindow(window:*mut c_void,command:i32)->i32;fn SetForegroundWindow(window:*mut c_void)->i32;}
        let name:Vec<u16>="Local\\PulsePanel.SingleInstance\0".encode_utf16().collect();
        unsafe {let mutex=CreateMutexW(std::ptr::null(),0,name.as_ptr());if !mutex.is_null() && GetLastError()==183 {
            if !std::env::args().any(|a|a=="--tray") {let title:Vec<u16>="PulsePanel\0".encode_utf16().collect();let window=FindWindowW(std::ptr::null(),title.as_ptr());if !window.is_null(){ShowWindow(window,9);SetForegroundWindow(window);}}
            return Ok(());
        }}
    }
    // Keep the monitor on Windows' power-saving graphics adapter.
    if let Ok(exe)=std::env::current_exe() {
        let mut command=Command::new("reg.exe");
        command.args(["add",r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences","/v"])
            .arg(exe).args(["/t","REG_SZ","/d","GpuPreference=1;","/f"]);
        #[cfg(windows)] {use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
        let _=command.stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let options=eframe::NativeOptions { viewport:egui::ViewportBuilder::default().with_title("PulsePanel").with_icon(icon::data()).with_inner_size([1000.0,760.0]).with_min_inner_size([800.0,580.0]).with_transparent(true).with_taskbar(false), renderer: eframe::Renderer::Glow, ..Default::default() };
    eframe::run_native("PulsePanel",options,Box::new(|_| {
        let mut settings=App::load();
        if !settings.clocks_fixed {settings.cpu_frequency=true;settings.gpu_frequency=true;settings.clocks_fixed=true;}
        let mut performance=performance::Runtime::default();
        performance.tick(&settings.performance);
        let gpu_paused=performance.efficiency;
        let (embedded,embedded_child)=App::start_embedded(settings.refresh_ms,gpu_paused);
        let fps_data=Arc::new(Mutex::new(HashMap::new()));
        let fps_child=if settings.fps {App::start_fps(fps_data.clone())} else {None};
        let mut app=App {performance,gpu_paused,profile_notice:String::new(),system:System::new_all(),components:Components::new_with_refreshed_list(),settings,last:Instant::now()-Duration::from_secs(10),gpu:Vec::new(),fans:Vec::new(),cpu_watts:None,cpu_temp:None,embedded,embedded_child,fps_data,fps_failed:fps_child.is_none(),fps_child,page:Page::Overview};
        app.refresh(); Ok(Box::new(app))
    }))
}
