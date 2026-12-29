use std::time::{Duration, Instant};

use chrono::Local;
use eframe::egui;
use egui::{Color32, RichText, Vec2};
use serde_json::Value;
use wacisland_widget_clock::ClockWidget;
use wacisland_widget_core::WidgetManager;
use wacisland_widget_counter::CounterWidget;
use wacisland_widget_sdk::{
    Color, NullLogger, RenderMode, RenderNode, SettingField, ThemeTokens, WidgetEvent, WidgetId,
};
use wacisland_widget_system::SystemWidget;

const CONFIG_PATH: &str = "widget-preview.json";

struct PreviewApp {
    manager: WidgetManager,
    selected: WidgetId,
    last_frame: Instant,
    status: String,
}

impl PreviewApp {
    fn new() -> Self {
        let mut manager = WidgetManager::new();
        manager.register(ClockWidget::new()).unwrap();
        manager.register(SystemWidget::new()).unwrap();
        manager.register(CounterWidget::new()).unwrap();

        if let Ok(json) = std::fs::read_to_string(CONFIG_PATH) {
            if let Err(error) = manager.apply_json(&json) {
                eprintln!("Could not load {CONFIG_PATH}: {error}");
            }
        }

        let selected = manager
            .ids()
            .first()
            .cloned()
            .unwrap_or_else(|| "clock".into());
        Self {
            manager,
            selected,
            last_frame: Instant::now(),
            status: "Ready".to_owned(),
        }
    }

    fn save(&mut self) {
        match self.manager.to_json() {
            Ok(json) => match std::fs::write(CONFIG_PATH, json) {
                Ok(()) => self.status = format!("Saved {CONFIG_PATH}"),
                Err(error) => self.status = format!("Save failed: {error}"),
            },
            Err(error) => self.status = format!("Save failed: {error}"),
        }
    }

    fn render_node(
        &mut self,
        ui: &mut egui::Ui,
        node: &RenderNode,
        widget_id: &WidgetId,
        now: chrono::DateTime<Local>,
    ) {
        match node {
            RenderNode::Column { spacing, children } => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = *spacing;
                    for child in children {
                        self.render_node(ui, child, widget_id, now);
                    }
                });
            }
            RenderNode::Row { spacing, children } => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = *spacing;
                    for child in children {
                        self.render_node(ui, child, widget_id, now);
                    }
                });
            }
            RenderNode::Text {
                text,
                size,
                color,
                bold,
            } => {
                let mut rich = RichText::new(text).size(*size).color(to_color32(*color));
                if *bold {
                    rich = rich.strong();
                }
                ui.label(rich);
            }
            RenderNode::Progress {
                value,
                color,
                height,
            } => {
                ui.add(
                    egui::ProgressBar::new(value.clamp(0.0, 1.0))
                        .fill(to_color32(*color))
                        .desired_height((*height).max(4.0)),
                );
            }
            RenderNode::Sparkline { values, color } => {
                let height = 30.0;
                let width = ui.available_width().max(120.0);
                ui.allocate_ui(Vec2::new(width, height), |ui| {
                    let rect = ui.max_rect();
                    if values.len() >= 2 {
                        let min = values.iter().copied().fold(f32::INFINITY, f32::min);
                        let max = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
                        let span = (max - min).max(0.001);
                        let points: Vec<_> = values
                            .iter()
                            .enumerate()
                            .map(|(index, value)| {
                                let x = rect.left()
                                    + rect.width() * index as f32 / (values.len() - 1) as f32;
                                let normalized = (*value - min) / span;
                                let y = rect.bottom() - rect.height() * normalized;
                                egui::pos2(x, y)
                            })
                            .collect();
                        ui.painter()
                            .line(points, egui::Stroke::new(2.0_f32, to_color32(*color)));
                    }
                });
            }
            RenderNode::Button { id, label } => {
                if ui.button(label).clicked() {
                    let _ = self.manager.dispatch_event(
                        widget_id,
                        WidgetEvent::ButtonClicked { id: id.clone() },
                        now,
                        &NullLogger,
                    );
                }
            }
            RenderNode::Spacer { size } => {
                ui.add_space(*size);
            }
            RenderNode::Divider => {
                ui.separator();
            }
        }
    }

    fn render_settings(&mut self, ui: &mut egui::Ui) {
        let id = self.selected.clone();
        let Ok(schema) = self.manager.settings_schema(&id) else {
            return;
        };

        ui.heading("Settings");
        ui.label(
            RichText::new("Expanded size is a host setting available to every widget.")
                .small()
                .color(Color32::from_rgb(150, 160, 185)),
        );
        ui.add_space(8.0);

        for field in schema {
            let key = field.key().to_owned();
            let current = self
                .manager
                .setting_value(&id, &key)
                .ok()
                .flatten()
                .unwrap_or_else(|| field.default_value());
            ui.add_space(6.0);
            match field {
                SettingField::Toggle {
                    label,
                    description,
                    default,
                    ..
                } => {
                    let mut value = current.as_bool().unwrap_or(default);
                    if ui.checkbox(&mut value, label).changed() {
                        let _ = self.manager.set_setting(&id, &key, Value::Bool(value));
                    }
                    if !description.is_empty() {
                        ui.label(
                            RichText::new(description)
                                .small()
                                .color(Color32::from_rgb(130, 140, 165)),
                        );
                    }
                }
                SettingField::Number {
                    label,
                    description,
                    min,
                    max,
                    step,
                    ..
                } => {
                    let mut value = current.as_f64().unwrap_or(min);
                    let slider_label = format!("{label}: {value:.0}");
                    let response = ui.add(
                        egui::Slider::new(&mut value, min..=max)
                            .step_by(step)
                            .text(slider_label),
                    );
                    if response.changed() {
                        let _ = self
                            .manager
                            .set_setting(&id, &key, serde_json::json!(value));
                    }
                    if !description.is_empty() {
                        ui.label(
                            RichText::new(description)
                                .small()
                                .color(Color32::from_rgb(130, 140, 165)),
                        );
                    }
                }
                SettingField::Text {
                    label,
                    description,
                    default,
                    ..
                } => {
                    ui.label(label);
                    let mut value = current.as_str().unwrap_or(&default).to_owned();
                    if ui.text_edit_singleline(&mut value).changed() {
                        let _ = self.manager.set_setting(&id, &key, Value::String(value));
                    }
                    if !description.is_empty() {
                        ui.label(
                            RichText::new(description)
                                .small()
                                .color(Color32::from_rgb(110, 120, 145)),
                        );
                    }
                }
                SettingField::Select {
                    label,
                    description,
                    default,
                    options,
                    ..
                } => {
                    let mut value = current.as_str().unwrap_or(&default).to_owned();
                    let mut changed = false;
                    egui::ComboBox::from_label(label)
                        .selected_text(
                            options
                                .iter()
                                .find(|option| option.value == value)
                                .map(|option| option.label.clone())
                                .unwrap_or_else(|| value.clone()),
                        )
                        .show_ui(ui, |ui| {
                            for option in options {
                                changed |= ui
                                    .selectable_value(
                                        &mut value,
                                        option.value.clone(),
                                        option.label,
                                    )
                                    .changed();
                            }
                        });
                    if changed {
                        let _ = self.manager.set_setting(&id, &key, Value::String(value));
                    }
                    if !description.is_empty() {
                        ui.label(
                            RichText::new(description)
                                .small()
                                .color(Color32::from_rgb(130, 140, 165)),
                        );
                    }
                }
            }
        }
    }
}

impl eframe::App for PreviewApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Local::now();
        let delta = self.last_frame.elapsed().min(Duration::from_secs(1));
        self.last_frame = Instant::now();
        self.manager.update_all(now, delta, &NullLogger);
        ctx.request_repaint_after(Duration::from_millis(100));

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("WacIsland Widget Preview");
                ui.separator();
                if ui.button("Save").clicked() {
                    self.save();
                }
                ui.label(&self.status);
            });
        });

        egui::SidePanel::left("widgets").show(ctx, |ui| {
            ui.heading("Widgets");
            let ids = self.manager.ids();
            for id in ids {
                let selected = id == self.selected;
                let enabled = self.manager.is_enabled(&id).unwrap_or(false);
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(selected, self.manager.manifest(&id).unwrap().name)
                        .clicked()
                    {
                        self.selected = id.clone();
                    }
                    let mut enabled_value = enabled;
                    if ui.checkbox(&mut enabled_value, "").changed() {
                        let _ = self.manager.set_enabled(&id, enabled_value);
                    }
                });
            }
        });

        egui::SidePanel::right("settings").show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.render_settings(ui));
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let id = self.selected.clone();
                let manifest = self.manager.manifest(&id).unwrap();
                let layout = self.manager.layout(&id).unwrap();
                ui.heading(&manifest.name);
                ui.label(
                    RichText::new(format!(
                        "{} • {} • capsule icon: {}",
                        manifest.id,
                        manifest.version,
                        if self.manager.supports_capsule_icon(&id).unwrap_or(false) {
                            "optional"
                        } else {
                            "none"
                        }
                    ))
                    .small()
                    .color(Color32::from_rgb(140, 150, 175)),
                );
                ui.add_space(10.0);

                ui.label(RichText::new("Compact").strong());
                if let Some(node) =
                    self.manager
                        .render(&id, RenderMode::Compact, now, ThemeTokens::default())
                {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(22, 26, 38))
                        .corner_radius(egui::CornerRadius::same(16))
                        .inner_margin(egui::Margin::same(14))
                        .show(ui, |ui| {
                            ui.set_max_width(layout.expanded_width);
                            self.render_node(ui, &node, &id, now);
                        });
                }

                ui.add_space(16.0);
                ui.label(RichText::new("Expanded").strong());
                if let Some(node) =
                    self.manager
                        .render(&id, RenderMode::Expanded, now, ThemeTokens::default())
                {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(22, 26, 38))
                        .corner_radius(egui::CornerRadius::same(20))
                        .inner_margin(egui::Margin::same(18))
                        .show(ui, |ui| {
                            ui.set_width((layout.expanded_width - 36.0).max(120.0));
                            ui.set_min_height((layout.expanded_height - 36.0).max(60.0));
                            self.render_node(ui, &node, &id, now);
                        });
                }
            });
        });
    }
}

fn to_color32(color: Color) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a)
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 720.0])
            .with_min_inner_size([820.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "WacIsland Widget Preview",
        options,
        Box::new(|_cc| Ok(Box::new(PreviewApp::new()))),
    )
}
