use std::time::Duration;

use chrono::Local;
use wacisland_widget_clock::ClockWidget;
use wacisland_widget_core::WidgetManager;
use wacisland_widget_counter::CounterWidget;
use wacisland_widget_sdk::{NullLogger, RenderMode, ThemeTokens};
use wacisland_widget_system::SystemWidget;

fn main() {
    let mut manager = WidgetManager::new();
    manager.register(ClockWidget::new()).unwrap();
    manager.register(SystemWidget::new()).unwrap();
    manager.register(CounterWidget::new()).unwrap();

    let now = Local::now();
    manager.update_all(now, Duration::from_millis(1100), &NullLogger);

    let widgets: Vec<_> = manager
        .ids()
        .into_iter()
        .map(|id| {
            let manifest = manager.manifest(&id).unwrap();
            let layout = manager.layout(&id).unwrap();
            let settings = manager.settings_schema(&id).unwrap();
            let compact = manager.render(&id, RenderMode::Compact, now, ThemeTokens::default());
            let expanded = manager.render(&id, RenderMode::Expanded, now, ThemeTokens::default());
            serde_json::json!({
                "manifest": manifest,
                "layout": layout,
                "supports_capsule_icon": manager.supports_capsule_icon(&id).unwrap_or(false),
                "settings": settings,
                "compact": compact,
                "expanded": expanded,
            })
        })
        .collect();

    let output = serde_json::json!({
        "api_version": wacisland_widget_sdk::API_VERSION,
        "generated_at": now,
        "widgets": widgets,
    });
    println!("{}", serde_json::to_string_pretty(&output).unwrap());
}
