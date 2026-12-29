//! Host-side widget runtime.
//!
//! The registry is intentionally boring: it owns widget instances, common
//! layout settings, per-widget settings and persistence. It does not know any
//! concrete widget type.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, time::Duration};
use thiserror::Error;
use wacisland_widget_sdk::{
    CapsuleIconSupport, CommonWidgetSettings, RenderContext, RenderMode, RenderNode, SettingField,
    ThemeTokens, Widget, WidgetContext, WidgetEvent, WidgetId, WidgetLayout, WidgetLogger,
    WidgetManifest, WidgetSettings,
};

pub const SETTING_ENABLED: &str = "enabled";
pub const SETTING_ORDER: &str = "order";
pub const SETTING_EXPANDED_WIDTH: &str = "expanded_width";
pub const SETTING_EXPANDED_HEIGHT: &str = "expanded_height";
pub const SETTING_SHOW_CAPSULE_ICON: &str = "show_capsule_icon";

#[derive(Debug, Error)]
pub enum WidgetError {
    #[error("widget already registered: {0}")]
    DuplicateWidget(WidgetId),
    #[error("widget not found: {0}")]
    NotFound(WidgetId),
    #[error("invalid value for setting {key}: {message}")]
    InvalidSetting { key: String, message: String },
    #[error("invalid persisted state: {0}")]
    InvalidState(String),
}

type Result<T> = std::result::Result<T, WidgetError>;

struct WidgetRecord {
    widget: Box<dyn Widget>,
    common: CommonWidgetSettings,
    values: BTreeMap<String, Value>,
}

impl WidgetRecord {
    fn manifest(&self) -> WidgetManifest {
        self.widget.manifest()
    }
}

#[derive(Default)]
pub struct WidgetManager {
    records: Vec<WidgetRecord>,
}

impl WidgetManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<W>(&mut self, widget: W) -> Result<WidgetId>
    where
        W: Widget + 'static,
    {
        let manifest = widget.manifest();
        if self.find_index(&manifest.id).is_some() {
            return Err(WidgetError::DuplicateWidget(manifest.id));
        }

        let order = self.records.len() as i32;
        let common = CommonWidgetSettings::from_manifest(&manifest, order);
        let mut values = BTreeMap::new();
        for field in widget.settings_schema() {
            values.insert(field.key().to_owned(), field.default_value());
        }

        self.records.push(WidgetRecord {
            widget: Box::new(widget),
            common,
            values,
        });
        Ok(manifest.id)
    }

    pub fn ids(&self) -> Vec<WidgetId> {
        let mut records: Vec<_> = self.records.iter().collect();
        records.sort_by_key(|record| record.common.order);
        records.iter().map(|record| record.manifest().id).collect()
    }

    pub fn contains(&self, id: &WidgetId) -> bool {
        self.find_index(id).is_some()
    }

    pub fn manifest(&self, id: &WidgetId) -> Option<WidgetManifest> {
        self.find_index(id)
            .map(|index| self.records[index].manifest())
    }

    pub fn common_settings(&self, id: &WidgetId) -> Option<CommonWidgetSettings> {
        self.find_index(id)
            .map(|index| self.records[index].common.clone())
    }

    pub fn layout(&self, id: &WidgetId) -> Option<WidgetLayout> {
        self.find_index(id)
            .map(|index| self.records[index].common.layout())
    }

    pub fn is_enabled(&self, id: &WidgetId) -> Option<bool> {
        self.find_index(id)
            .map(|index| self.records[index].common.enabled)
    }

    pub fn set_enabled(&mut self, id: &WidgetId, enabled: bool) -> Result<()> {
        let index = self.index(id)?;
        self.records[index].common.enabled = enabled;
        Ok(())
    }

    pub fn supports_capsule_icon(&self, id: &WidgetId) -> Option<bool> {
        self.find_index(id).map(|index| {
            !matches!(
                self.records[index].manifest().capabilities.capsule_icon,
                CapsuleIconSupport::None
            )
        })
    }

    /// Returns common host settings first, followed by widget-owned settings.
    /// Expanded width and height are therefore always present for every widget.
    pub fn settings_schema(&self, id: &WidgetId) -> Result<Vec<SettingField>> {
        let index = self.index(id)?;
        let manifest = self.records[index].manifest();
        let mut fields = vec![
            SettingField::Number {
                key: SETTING_EXPANDED_WIDTH.to_owned(),
                label: "Expanded Width".to_owned(),
                description: "Width of the expanded widget page".to_owned(),
                default: manifest.layout.width.default as f64,
                min: manifest.layout.width.min as f64,
                max: manifest.layout.width.max as f64,
                step: 1.0,
            },
            SettingField::Number {
                key: SETTING_EXPANDED_HEIGHT.to_owned(),
                label: "Expanded Height".to_owned(),
                description: "Height of the expanded widget page".to_owned(),
                default: manifest.layout.height.default as f64,
                min: manifest.layout.height.min as f64,
                max: manifest.layout.height.max as f64,
                step: 1.0,
            },
        ];

        if !matches!(manifest.capabilities.capsule_icon, CapsuleIconSupport::None) {
            fields.push(SettingField::Toggle {
                key: SETTING_SHOW_CAPSULE_ICON.to_owned(),
                label: "Show Capsule Icon".to_owned(),
                description: "Show this widget's icon in the collapsed capsule".to_owned(),
                default: self.records[index].common.show_capsule_icon,
            });
        }

        fields.extend(self.records[index].widget.settings_schema());
        Ok(fields)
    }

    pub fn setting_value(&self, id: &WidgetId, key: &str) -> Result<Option<Value>> {
        let index = self.index(id)?;
        let record = &self.records[index];
        let value = match key {
            SETTING_ENABLED => Value::Bool(record.common.enabled),
            SETTING_ORDER => Value::from(record.common.order),
            SETTING_EXPANDED_WIDTH => Value::from(record.common.expanded_width),
            SETTING_EXPANDED_HEIGHT => Value::from(record.common.expanded_height),
            SETTING_SHOW_CAPSULE_ICON => Value::Bool(record.common.show_capsule_icon),
            _ => record.values.get(key).cloned().unwrap_or(Value::Null),
        };
        Ok(Some(value))
    }

    pub fn set_setting(&mut self, id: &WidgetId, key: &str, value: Value) -> Result<()> {
        let index = self.index(id)?;
        let manifest = self.records[index].manifest();

        match key {
            SETTING_ENABLED => {
                self.records[index].common.enabled = value
                    .as_bool()
                    .ok_or_else(|| invalid_setting(key, "expected a boolean"))?;
            }
            SETTING_ORDER => {
                self.records[index].common.order = value
                    .as_i64()
                    .and_then(|number| i32::try_from(number).ok())
                    .ok_or_else(|| invalid_setting(key, "expected an integer"))?;
            }
            SETTING_EXPANDED_WIDTH => {
                let width = value
                    .as_f64()
                    .ok_or_else(|| invalid_setting(key, "expected a number"))?;
                self.records[index].common.expanded_width =
                    manifest.layout.width.clamp(width as f32);
            }
            SETTING_EXPANDED_HEIGHT => {
                let height = value
                    .as_f64()
                    .ok_or_else(|| invalid_setting(key, "expected a number"))?;
                self.records[index].common.expanded_height =
                    manifest.layout.height.clamp(height as f32);
            }
            SETTING_SHOW_CAPSULE_ICON => {
                if matches!(manifest.capabilities.capsule_icon, CapsuleIconSupport::None) {
                    return Err(invalid_setting(
                        key,
                        "this widget does not have a capsule icon",
                    ));
                }
                self.records[index].common.show_capsule_icon = value
                    .as_bool()
                    .ok_or_else(|| invalid_setting(key, "expected a boolean"))?;
            }
            _ => {
                let field = self.records[index]
                    .widget
                    .settings_schema()
                    .into_iter()
                    .find(|field| field.key() == key)
                    .ok_or_else(|| invalid_setting(key, "unknown setting"))?;
                field
                    .validate(&value)
                    .map_err(|message| WidgetError::InvalidSetting {
                        key: key.to_owned(),
                        message,
                    })?;
                self.records[index].values.insert(key.to_owned(), value);
            }
        }
        Ok(())
    }

    pub fn move_order(&mut self, id: &WidgetId, delta: i32) -> Result<()> {
        let mut ordered = self.ids();
        let current = ordered
            .iter()
            .position(|candidate| candidate == id)
            .ok_or_else(|| WidgetError::NotFound(id.clone()))?;
        let target = (current as i32 + delta).clamp(0, ordered.len() as i32 - 1) as usize;
        if current == target {
            return Ok(());
        }
        let moved = ordered.remove(current);
        ordered.insert(target, moved);
        for (order, widget_id) in ordered.into_iter().enumerate() {
            self.set_setting(&widget_id, SETTING_ORDER, Value::from(order as i32))?;
        }
        Ok(())
    }

    pub fn update_all(&mut self, now: DateTime<Local>, delta: Duration, logger: &dyn WidgetLogger) {
        for record in &mut self.records {
            if !record.common.enabled {
                continue;
            }
            let settings = SettingsView {
                values: &record.values,
            };
            let context = WidgetContext {
                now,
                settings: &settings,
                logger,
            };
            record.widget.update(&context, delta);
        }
    }

    pub fn render(
        &self,
        id: &WidgetId,
        mode: RenderMode,
        now: DateTime<Local>,
        theme: ThemeTokens,
    ) -> Option<RenderNode> {
        let index = self.find_index(id)?;
        let record = &self.records[index];
        if !record.common.enabled {
            return None;
        }
        let settings = SettingsView {
            values: &record.values,
        };
        let context = RenderContext {
            now,
            mode,
            theme,
            layout: record.common.layout(),
            settings: &settings,
        };
        Some(record.widget.render(&context))
    }

    pub fn dispatch_event(
        &mut self,
        id: &WidgetId,
        event: WidgetEvent,
        now: DateTime<Local>,
        logger: &dyn WidgetLogger,
    ) -> Result<()> {
        let index = self.index(id)?;
        let record = &mut self.records[index];
        let settings = SettingsView {
            values: &record.values,
        };
        let context = WidgetContext {
            now,
            settings: &settings,
            logger,
        };
        record.widget.on_event(event, &context);
        Ok(())
    }

    pub fn to_json(&self) -> Result<String> {
        let state = PersistedState {
            version: 1,
            widgets: self
                .records
                .iter()
                .map(|record| {
                    (
                        record.manifest().id.to_string(),
                        PersistedWidget {
                            common: record.common.clone(),
                            values: record.values.clone(),
                        },
                    )
                })
                .collect(),
        };
        serde_json::to_string_pretty(&state)
            .map_err(|error| WidgetError::InvalidState(error.to_string()))
    }

    pub fn apply_json(&mut self, json: &str) -> Result<()> {
        let state: PersistedState = serde_json::from_str(json)
            .map_err(|error| WidgetError::InvalidState(error.to_string()))?;
        if state.version != 1 {
            return Err(WidgetError::InvalidState(format!(
                "unsupported state version: {}",
                state.version
            )));
        }

        for record in &mut self.records {
            let id = record.manifest().id;
            let Some(saved) = state.widgets.get(id.as_str()) else {
                continue;
            };
            let mut common = saved.common.clone();
            common.sanitize(&record.manifest());
            record.common = common;

            for field in record.widget.settings_schema() {
                if let Some(value) = saved.values.get(field.key()) {
                    field
                        .validate(value)
                        .map_err(|message| WidgetError::InvalidSetting {
                            key: field.key().to_owned(),
                            message,
                        })?;
                    record.values.insert(field.key().to_owned(), value.clone());
                }
            }
        }
        Ok(())
    }

    fn find_index(&self, id: &WidgetId) -> Option<usize> {
        self.records
            .iter()
            .position(|record| record.manifest().id == *id)
    }

    fn index(&self, id: &WidgetId) -> Result<usize> {
        self.find_index(id)
            .ok_or_else(|| WidgetError::NotFound(id.clone()))
    }
}

struct SettingsView<'a> {
    values: &'a BTreeMap<String, Value>,
}

impl WidgetSettings for SettingsView<'_> {
    fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedState {
    version: u32,
    widgets: BTreeMap<String, PersistedWidget>,
}

#[derive(Debug, Serialize, Deserialize)]
struct PersistedWidget {
    common: CommonWidgetSettings,
    values: BTreeMap<String, Value>,
}

fn invalid_setting(key: &str, message: &str) -> WidgetError {
    WidgetError::InvalidSetting {
        key: key.to_owned(),
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wacisland_widget_sdk::{CapsuleIconSupport, DimensionConstraint, LayoutConstraints};

    struct TestWidget;

    impl Widget for TestWidget {
        fn manifest(&self) -> WidgetManifest {
            WidgetManifest {
                id: "test".into(),
                name: "Test".into(),
                version: "1.0.0".into(),
                description: String::new(),
                capabilities: Default::default(),
                layout: LayoutConstraints {
                    width: DimensionConstraint {
                        default: 320.0,
                        min: 240.0,
                        max: 900.0,
                    },
                    height: DimensionConstraint {
                        default: 142.0,
                        min: 100.0,
                        max: 600.0,
                    },
                },
            }
        }

        fn settings_schema(&self) -> Vec<SettingField> {
            vec![SettingField::Toggle {
                key: "flag".into(),
                label: "Flag".into(),
                description: String::new(),
                default: true,
            }]
        }

        fn render(&self, _ctx: &RenderContext<'_>) -> RenderNode {
            RenderNode::Text {
                text: "test".into(),
                size: 14.0,
                color: Default::default(),
                bold: false,
            }
        }
    }

    struct IconWidget(TestWidget);

    impl Widget for IconWidget {
        fn manifest(&self) -> WidgetManifest {
            let mut manifest = self.0.manifest();
            manifest.id = "icon".into();
            manifest.capabilities.capsule_icon = CapsuleIconSupport::Optional {
                default_visible: true,
            };
            manifest
        }

        fn settings_schema(&self) -> Vec<SettingField> {
            self.0.settings_schema()
        }

        fn render(&self, ctx: &RenderContext<'_>) -> RenderNode {
            self.0.render(ctx)
        }
    }

    #[test]
    fn every_widget_gets_width_and_height_settings() {
        let mut manager = WidgetManager::new();
        let id = manager.register(TestWidget).unwrap();
        let schema = manager.settings_schema(&id).unwrap();
        assert!(schema
            .iter()
            .any(|field| field.key() == SETTING_EXPANDED_WIDTH));
        assert!(schema
            .iter()
            .any(|field| field.key() == SETTING_EXPANDED_HEIGHT));
        assert!(!schema
            .iter()
            .any(|field| field.key() == SETTING_SHOW_CAPSULE_ICON));
    }

    #[test]
    fn capsule_icon_setting_is_opt_in() {
        let mut manager = WidgetManager::new();
        let id = manager.register(IconWidget(TestWidget)).unwrap();
        let schema = manager.settings_schema(&id).unwrap();
        assert!(schema
            .iter()
            .any(|field| field.key() == SETTING_SHOW_CAPSULE_ICON));
        manager
            .set_setting(&id, SETTING_SHOW_CAPSULE_ICON, Value::Bool(false))
            .unwrap();
        assert!(!manager.layout(&id).unwrap().show_capsule_icon);
    }

    #[test]
    fn width_and_height_are_clamped_to_widget_constraints() {
        let mut manager = WidgetManager::new();
        let id = manager.register(TestWidget).unwrap();
        manager
            .set_setting(&id, SETTING_EXPANDED_WIDTH, Value::from(10.0))
            .unwrap();
        manager
            .set_setting(&id, SETTING_EXPANDED_HEIGHT, Value::from(10_000.0))
            .unwrap();
        let layout = manager.layout(&id).unwrap();
        assert_eq!(layout.expanded_width, 240.0);
        assert_eq!(layout.expanded_height, 600.0);
    }

    #[test]
    fn state_round_trip_preserves_common_and_custom_settings() {
        let mut manager = WidgetManager::new();
        let id = manager.register(TestWidget).unwrap();
        manager
            .set_setting(&id, SETTING_EXPANDED_WIDTH, Value::from(411.0))
            .unwrap();
        manager
            .set_setting(&id, "flag", Value::Bool(false))
            .unwrap();
        let json = manager.to_json().unwrap();

        let mut restored = WidgetManager::new();
        restored.register(TestWidget).unwrap();
        restored.apply_json(&json).unwrap();
        assert_eq!(restored.layout(&id).unwrap().expanded_width, 411.0);
        assert_eq!(
            restored.setting_value(&id, "flag").unwrap(),
            Some(Value::Bool(false))
        );
    }
}
