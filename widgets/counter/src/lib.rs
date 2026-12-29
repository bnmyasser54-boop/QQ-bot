use wacisland_widget_sdk::{
    CapsuleIconSupport, DimensionConstraint, LayoutConstraints, RenderContext, RenderMode,
    RenderNode, SettingField, Widget, WidgetCapabilities, WidgetContext, WidgetEvent,
    WidgetManifest,
};

#[derive(Debug, Default)]
pub struct CounterWidget {
    count: i64,
}

impl CounterWidget {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Widget for CounterWidget {
    fn manifest(&self) -> WidgetManifest {
        WidgetManifest {
            id: "counter".into(),
            name: "Counter".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            description: "A tiny interactive widget with no capsule icon.".into(),
            capabilities: WidgetCapabilities {
                capsule_icon: CapsuleIconSupport::None,
                expandable: true,
            },
            layout: LayoutConstraints {
                width: DimensionConstraint {
                    default: 260.0,
                    min: 200.0,
                    max: 520.0,
                },
                height: DimensionConstraint {
                    default: 120.0,
                    min: 90.0,
                    max: 300.0,
                },
            },
        }
    }

    fn settings_schema(&self) -> Vec<SettingField> {
        vec![
            SettingField::Text {
                key: "title".into(),
                label: "Title".into(),
                description: "Heading shown above the counter.".into(),
                default: "Counter".into(),
            },
            SettingField::Number {
                key: "step".into(),
                label: "Step".into(),
                description: "How much each click adds.".into(),
                default: 1.0,
                min: 1.0,
                max: 100.0,
                step: 1.0,
            },
        ]
    }

    fn render(&self, ctx: &RenderContext<'_>) -> RenderNode {
        let title = ctx.settings.string("title", "Counter");
        match ctx.mode {
            RenderMode::Compact => RenderNode::Row {
                spacing: 8.0,
                children: vec![RenderNode::Text {
                    text: format!("{title}: {}", self.count),
                    size: 14.0,
                    color: ctx.theme.text,
                    bold: true,
                }],
            },
            RenderMode::Expanded => RenderNode::Column {
                spacing: 10.0,
                children: vec![
                    RenderNode::Text {
                        text: title,
                        size: 14.0,
                        color: ctx.theme.muted_text,
                        bold: false,
                    },
                    RenderNode::Text {
                        text: self.count.to_string(),
                        size: (ctx.layout.expanded_height * 0.36).clamp(28.0, 56.0),
                        color: ctx.theme.accent,
                        bold: true,
                    },
                    RenderNode::Button {
                        id: "increment".into(),
                        label: "Add".into(),
                    },
                ],
            },
        }
    }

    fn on_event(&mut self, event: WidgetEvent, ctx: &WidgetContext<'_>) {
        if let WidgetEvent::ButtonClicked { id } = event {
            if id == "increment" {
                self.count += ctx.settings.f64("step", 1.0).round() as i64;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Local;
    use wacisland_widget_sdk::{NullLogger, ThemeTokens, WidgetLayout, WidgetSettings};

    struct Settings {
        step: serde_json::Value,
    }

    impl WidgetSettings for Settings {
        fn get(&self, key: &str) -> Option<&serde_json::Value> {
            match key {
                "step" => Some(&self.step),
                _ => None,
            }
        }
    }

    #[test]
    fn counter_has_no_capsule_icon_setting() {
        assert!(matches!(
            CounterWidget::new().manifest().capabilities.capsule_icon,
            CapsuleIconSupport::None
        ));
    }

    #[test]
    fn button_event_uses_configured_step() {
        let mut widget = CounterWidget::new();
        let settings = Settings {
            step: serde_json::json!(5),
        };
        let logger = NullLogger;
        let ctx = WidgetContext {
            now: Local::now(),
            settings: &settings,
            logger: &logger,
        };
        widget.on_event(
            WidgetEvent::ButtonClicked {
                id: "increment".into(),
            },
            &ctx,
        );
        let render_ctx = RenderContext {
            now: Local::now(),
            mode: RenderMode::Compact,
            theme: ThemeTokens::default(),
            layout: WidgetLayout {
                expanded_width: 260.0,
                expanded_height: 120.0,
                show_capsule_icon: false,
            },
            settings: &settings,
        };
        let RenderNode::Row { children, .. } = widget.render(&render_ctx) else {
            panic!("expected row");
        };
        assert!(format!("{children:?}").contains('5'));
    }
}
