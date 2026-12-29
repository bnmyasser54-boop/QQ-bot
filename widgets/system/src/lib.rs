use std::time::{Duration, Instant};
use sysinfo::System;
use wacisland_widget_sdk::{
    CapsuleIconSupport, Color, DimensionConstraint, LayoutConstraints, RenderContext, RenderMode,
    RenderNode, SettingField, Widget, WidgetCapabilities, WidgetContext, WidgetManifest,
};

pub struct SystemWidget {
    system: System,
    last_refresh: Instant,
    cpu_usage: f32,
    memory_used: f64,
    memory_total: f64,
}

impl SystemWidget {
    pub fn new() -> Self {
        Self {
            system: System::new(),
            last_refresh: Instant::now(),
            cpu_usage: 0.0,
            memory_used: 0.0,
            memory_total: 0.0,
        }
    }

    fn refresh(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.cpu_usage = self.system.global_cpu_usage().clamp(0.0, 100.0);
        self.memory_total = self.system.total_memory() as f64;
        self.memory_used = self.system.used_memory() as f64;
        self.last_refresh = Instant::now();
    }
}

impl Default for SystemWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for SystemWidget {
    fn manifest(&self) -> WidgetManifest {
        WidgetManifest {
            id: "system".into(),
            name: "System".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "CPU, memory and uptime monitor.".into(),
            capabilities: WidgetCapabilities {
                capsule_icon: CapsuleIconSupport::Optional {
                    default_visible: true,
                },
                expandable: true,
            },
            layout: LayoutConstraints {
                width: DimensionConstraint {
                    default: 360.0,
                    min: 280.0,
                    max: 760.0,
                },
                height: DimensionConstraint {
                    default: 190.0,
                    min: 140.0,
                    max: 420.0,
                },
            },
        }
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField::Number {
                key: "refresh_ms".into(),
                label: "Refresh interval".into(),
                description: "How often system counters are sampled.".into(),
                default: 1000.0,
                min: 250.0,
                max: 10_000.0,
                step: 50.0,
            },
            SettingField::Toggle {
                key: "show_memory".into(),
                label: "Show memory".into(),
                description: "Display RAM usage.".into(),
                default: true,
            },
            SettingField::Toggle {
                key: "show_uptime".into(),
                label: "Show uptime".into(),
                description: "Display how long the system has been running.".into(),
                default: true,
            },
        ]
    }

    fn update(&mut self, ctx: &WidgetContext<'_>, _delta: Duration) {
        let refresh_ms = ctx.settings.f64("refresh_ms", 1000.0).max(100.0);
        if self.last_refresh.elapsed() >= Duration::from_millis(refresh_ms as u64) {
            self.refresh();
        }
    }

    fn render(&self, ctx: &RenderContext<'_>) -> RenderNode {
        let memory_percent = if self.memory_total > 0.0 {
            (self.memory_used / self.memory_total * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        match ctx.mode {
            RenderMode::Compact => RenderNode::Row {
                spacing: 10.0,
                children: vec![
                    RenderNode::Text {
                        text: format!("CPU {:>4.1}%", self.cpu_usage),
                        size: 13.0,
                        color: ctx.theme.text,
                        bold: true,
                    },
                    RenderNode::Text {
                        text: format!("RAM {:>4.1}%", memory_percent),
                        size: 13.0,
                        color: ctx.theme.muted_text,
                        bold: false,
                    },
                ],
            },
            RenderMode::Expanded => {
                let mut children = vec![
                    RenderNode::Text {
                        text: format!("CPU  {:.1}%", self.cpu_usage),
                        size: 15.0,
                        color: ctx.theme.text,
                        bold: true,
                    },
                    RenderNode::Progress {
                        value: self.cpu_usage / 100.0,
                        color: ctx.theme.accent,
                        height: 9.0,
                    },
                    RenderNode::Spacer { size: 6.0 },
                ];

                if ctx.settings.bool("show_memory", true) {
                    children.push(RenderNode::Text {
                        text: format!(
                            "Memory  {:.1} / {:.1} GB",
                            self.memory_used / 1024.0 / 1024.0 / 1024.0,
                            self.memory_total / 1024.0 / 1024.0 / 1024.0
                        ),
                        size: 14.0,
                        color: ctx.theme.text,
                        bold: true,
                    });
                    children.push(RenderNode::Progress {
                        value: (memory_percent / 100.0) as f32,
                        color: ctx.theme.success,
                        height: 9.0,
                    });
                    children.push(RenderNode::Spacer { size: 6.0 });
                }

                if ctx.settings.bool("show_uptime", true) {
                    children.push(RenderNode::Text {
                        text: format!("Uptime  {}", format_uptime(System::uptime())),
                        size: 12.0,
                        color: Color::rgb(150, 165, 195),
                        bold: false,
                    });
                }

                RenderNode::Column {
                    spacing: 6.0,
                    children,
                }
            }
        }
    }
}

fn format_uptime(seconds: u64) -> String {
    let days = seconds / 86_400;
    let hours = (seconds % 86_400) / 3_600;
    let minutes = (seconds % 3_600) / 60;
    if days > 0 {
        format!("{days}d {hours}h {minutes}m")
    } else if hours > 0 {
        format!("{hours}h {minutes}m")
    } else {
        format!("{minutes}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uptime_format_is_human_readable() {
        assert_eq!(format_uptime(65), "1m");
        assert_eq!(format_uptime(3_665), "1h 1m");
        assert_eq!(format_uptime(90_061), "1d 1h 1m");
    }

    #[test]
    fn manifest_has_layout_constraints() {
        let manifest = SystemWidget::new().manifest();
        assert!(manifest.layout.width.max > manifest.layout.width.default);
        assert!(manifest.layout.height.max > manifest.layout.height.default);
    }
}
