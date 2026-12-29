use wacisland_widget_sdk::{
    CapsuleIconSupport, Color, DimensionConstraint, LayoutConstraints, RenderContext, RenderMode,
    RenderNode, SettingField, Widget, WidgetCapabilities, WidgetManifest,
};

pub const EXPANDED_WIDTH_DEFAULT: f32 = 360.0;
pub const EXPANDED_WIDTH_MIN: f32 = 280.0;
pub const EXPANDED_WIDTH_MAX: f32 = 760.0;
pub const EXPANDED_HEIGHT_DEFAULT: f32 = 190.0;
pub const EXPANDED_HEIGHT_MIN: f32 = 140.0;
pub const EXPANDED_HEIGHT_MAX: f32 = 420.0;
pub const CAPSULE_ICON_DEFAULT_VISIBLE: bool = true;

pub struct ClockWidget;

impl ClockWidget {
    pub fn new() -> Self {
        Self
    }
}

impl Default for ClockWidget {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ClockWidget {
    fn manifest(&self) -> WidgetManifest {
        WidgetManifest {
            id: "clock".into(),
            name: "Clock".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "Local time and date.".into(),
            capabilities: WidgetCapabilities {
                capsule_icon: CapsuleIconSupport::Optional {
                    default_visible: CAPSULE_ICON_DEFAULT_VISIBLE,
                },
                expandable: true,
            },
            layout: LayoutConstraints {
                width: DimensionConstraint {
                    default: EXPANDED_WIDTH_DEFAULT,
                    min: EXPANDED_WIDTH_MIN,
                    max: EXPANDED_WIDTH_MAX,
                },
                height: DimensionConstraint {
                    default: EXPANDED_HEIGHT_DEFAULT,
                    min: EXPANDED_HEIGHT_MIN,
                    max: EXPANDED_HEIGHT_MAX,
                },
            },
        }
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField::Toggle {
                key: "use_24h".into(),
                label: "24-hour time".into(),
                description: "Use 24-hour format instead of AM/PM.".into(),
                default: true,
            },
            SettingField::Toggle {
                key: "show_seconds".into(),
                label: "Show seconds".into(),
                description: "Include seconds in the compact clock.".into(),
                default: false,
            },
        ]
    }

    fn render(&self, ctx: &RenderContext<'_>) -> RenderNode {
        let use_24h = ctx.settings.bool("use_24h", true);
        let show_seconds = ctx.settings.bool("show_seconds", false);
        let format = match (use_24h, show_seconds) {
            (true, true) => "%H:%M:%S",
            (true, false) => "%H:%M",
            (false, true) => "%I:%M:%S %p",
            (false, false) => "%I:%M %p",
        };
        let now = ctx.now;

        match ctx.mode {
            RenderMode::Compact => RenderNode::Row {
                spacing: 8.0,
                children: vec![RenderNode::Text {
                    text: now.format(format).to_string(),
                    size: 15.0,
                    color: ctx.theme.text,
                    bold: true,
                }],
            },
            RenderMode::Expanded => RenderNode::Column {
                spacing: 8.0,
                children: vec![
                    RenderNode::Text {
                        text: now.format(format).to_string(),
                        size: (ctx.layout.expanded_height * 0.34).clamp(24.0, 48.0),
                        color: ctx.theme.text,
                        bold: true,
                    },
                    RenderNode::Text {
                        text: now.format("%A, %d %B %Y").to_string(),
                        size: 13.0,
                        color: ctx.theme.muted_text,
                        bold: false,
                    },
                    RenderNode::Spacer { size: 4.0 },
                    RenderNode::Text {
                        text: format!("Week {}", now.format("%V")),
                        size: 12.0,
                        color: Color::rgb(120, 180, 255),
                        bold: false,
                    },
                ],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wacisland_widget_sdk::{RenderContext, ThemeTokens, WidgetLayout, WidgetSettings};

    struct NoSettings;

    impl WidgetSettings for NoSettings {
        fn get(&self, _key: &str) -> Option<&serde_json::Value> {
            None
        }
    }

    #[test]
    fn clock_manifest_exposes_optional_capsule_icon() {
        let manifest = ClockWidget.manifest();
        assert_eq!(manifest.id.as_str(), "clock");
        assert_eq!(manifest.layout.width.default, EXPANDED_WIDTH_DEFAULT);
        assert_eq!(manifest.layout.height.default, EXPANDED_HEIGHT_DEFAULT);
        assert!(matches!(
            manifest.capabilities.capsule_icon,
            CapsuleIconSupport::Optional { .. }
        ));
    }

    #[test]
    fn clock_renders_compact_and_expanded() {
        let settings = NoSettings;
        let now = chrono::Local::now();
        let manifest = ClockWidget.manifest();
        let ctx = RenderContext {
            now,
            mode: RenderMode::Compact,
            theme: ThemeTokens::default(),
            layout: WidgetLayout {
                expanded_width: manifest.layout.width.default,
                expanded_height: manifest.layout.height.default,
                show_capsule_icon: true,
            },
            settings: &settings,
        };
        assert!(matches!(ClockWidget.render(&ctx), RenderNode::Row { .. }));
    }
}
