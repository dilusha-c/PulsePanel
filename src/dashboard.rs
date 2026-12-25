use eframe::egui::{self, Color32, RichText};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
const MINT: Color32 = Color32::from_rgb(83, 225, 184);
#[derive(Clone)]
struct History {
    last: Instant,
    cpu: VecDeque<f32>,
    gpu: VecDeque<f32>,
}
pub fn theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = Color32::from_rgb(13, 18, 27);
    style.visuals.window_fill = Color32::from_rgb(19, 26, 38);
    style.visuals.selection.bg_fill = Color32::from_rgb(25, 77, 70);
    style.visuals.selection.stroke = egui::Stroke::new(1.0_f32, MINT);
    style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 38, 52);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(37, 59, 72);
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(12.0, 8.0);
    ctx.set_style(style);
}
fn metric(rows: &[String], prefix: &str) -> String {
    rows.iter()
        .find_map(|row| row.strip_prefix(prefix))
        .unwrap_or("N/A")
        .to_owned()
}
fn temperature(value: &str) -> Option<f32> {
    value
        .split_whitespace()
        .next()?
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}
fn mean(values: &VecDeque<f32>) -> String {
    if values.is_empty() {
        "N/A".into()
    } else {
        format!("{:.1} °C", values.iter().sum::<f32>() / values.len() as f32)
    }
}
fn card(ui: &mut egui::Ui, title: &str, value: &str, detail: &str) {
    egui::Frame::group(ui.style())
        .fill(Color32::from_rgb(21, 30, 43))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 2.0).max(20.0));
            ui.set_min_height(88.0);
            ui.label(
                RichText::new(title)
                    .size(12.0)
                    .color(Color32::from_rgb(145, 162, 183)),
            );
            ui.label(RichText::new(value).size(24.0).strong().color(MINT));
            ui.label(
                RichText::new(detail)
                    .size(12.0)
                    .color(Color32::from_rgb(166, 181, 199)),
            );
        });
}
pub fn show(ui: &mut egui::Ui, rows: &[String], battery: &str, status: &str, efficiency: bool) {
    ui.label(RichText::new("SYSTEM OVERVIEW").size(11.0).color(MINT));
    ui.heading(RichText::new("Your PC, at a glance").size(28.0));
    ui.label("Live hardware readings, thermal trends, and battery awareness.");
    ui.add_space(12.0);
    let cpu_temp = metric(rows, "CPU temperature: ");
    let gpu_temp = metric(rows, "GPU temperature: ");
    let id = egui::Id::new("dashboard_temperature_history");
    let mut history = ui
        .ctx()
        .data_mut(|d| d.get_temp::<History>(id))
        .unwrap_or(History {
            last: Instant::now() - Duration::from_secs(3),
            cpu: VecDeque::new(),
            gpu: VecDeque::new(),
        });
    if history.last.elapsed() >= Duration::from_secs(2) {
        history.last = Instant::now();
        for (value, history) in [(&cpu_temp, &mut history.cpu), (&gpu_temp, &mut history.gpu)] {
            if let Some(temp) = temperature(value) {
                history.push_back(temp);
                if history.len() > 150 {
                    history.pop_front();
                }
            }
        }
    }
    let cpu_average = mean(&history.cpu);
    let gpu_average = mean(&history.gpu);
    ui.ctx().data_mut(|d| d.insert_temp(id, history));
    ui.columns(2, |c| {
        card(
            &mut c[0],
            "CPU LOAD",
            &metric(rows, "CPU usage: "),
            &format!(
                "{} · {}",
                metric(rows, "CPU clock: "),
                metric(rows, "CPU package power: ")
            ),
        );
        card(
            &mut c[1],
            "GPU LOAD",
            &metric(rows, "GPU usage: "),
            &format!(
                "{} · {}",
                metric(rows, "GPU clock: "),
                metric(rows, "GPU power: ")
            ),
        );
    });
    ui.columns(2, |c| {
        card(
            &mut c[0],
            "CPU TEMPERATURE",
            &cpu_temp,
            &format!("Recent average {cpu_average}"),
        );
        card(
            &mut c[1],
            "GPU TEMPERATURE",
            &gpu_temp,
            &format!("Recent average {gpu_average}"),
        );
    });
    ui.columns(2, |c| {
        card(
            &mut c[0],
            "SYSTEM MEMORY",
            &metric(rows, "Memory: "),
            "Used / installed memory",
        );
        card(
            &mut c[1],
            "BATTERY & POWER",
            battery,
            if efficiency {
                "Efficiency requested · GPU monitoring paused"
            } else {
                "See Performance for charger and battery profiles"
            },
        );
    });
    ui.add_space(12.0);
    ui.heading("Power & battery insights");
    ui.label(status);
    ui.label("Temperature averages use up to 150 recent available samples, collected while this page is open. Missing sensors are excluded.");
    egui::Frame::group(ui.style()).show(ui,|ui|{
        ui.label(RichText::new("WHAT AFFECTS BATTERY LIFE").strong().color(MINT));
        for text in ["Display: 60 Hz and lower brightness usually reduce power use.","CPU: disabling boost can reduce power and heat, with lower peak performance.","GPU: games, external displays, and monitoring tools can keep NVIDIA active.","Background apps: close unused games, launchers, and hardware monitoring tools.","Sensor watts show individual components; they are not total laptop power or measured battery savings."]{ui.label(text);}
    });
    ui.add_space(10.0);
    ui.heading("Selected live metrics");
    egui::Grid::new("dashboard_details")
        .num_columns(2)
        .striped(true)
        .spacing([24.0, 8.0])
        .show(ui, |ui| {
            for row in rows {
                if let Some((name, value)) = row.split_once(": ") {
                    ui.label(name);
                    ui.label(RichText::new(value).color(MINT));
                    ui.end_row();
                }
            }
        });
}
