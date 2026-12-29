//! WacIsland widget SDK.
//!
//! Widgets implement [`Widget`] and return a renderer-agnostic [`RenderNode`]
//! tree. The host remains responsible for drawing, persistence, scheduling and
//! settings UI. This keeps widget crates small, testable and independent from
//! the Windows renderer.

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::{fmt, time::Duration};

pub const API_VERSION: u32 = 1;

/// String-based widget identifier. The host never needs a central enum.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WidgetId(pub String);

impl WidgetId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for WidgetId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for WidgetId {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl fmt::Display for WidgetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WidgetManifest {
    pub id: WidgetId,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub capabilities: WidgetCapabilities,
    #[serde(default)]
    pub layout: LayoutConstraints,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct WidgetCapabilities {
    /// Whether this widget has an icon in the collapsed capsule.
    #[serde(default)]
    pub capsule_icon: CapsuleIconSupport,
    #[serde(default = "default_true")]
    pub expandable: bool,
}

impl Default for WidgetCapabilities {
    fn default() -> Self {
        Self {
            capsule_icon: CapsuleIconSupport::None,
            expandable: true,
        }
    }
}

/// `None` means the host must not show a capsule-icon setting for this widget.
/// `Optional` means the widget has an icon and the user may hide it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum CapsuleIconSupport {
    #[default]
    None,
    Optional {
        #[serde(default = "default_true")]
        default_visible: bool,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct LayoutConstraints {
    pub width: DimensionConstraint,
    pub height: DimensionConstraint,
}

impl Default for LayoutConstraints {
    fn default() -> Self {
        Self {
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
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct DimensionConstraint {
    pub default: f32,
    pub min: f32,
    pub max: f32,
}

impl DimensionConstraint {
    pub fn clamp(&self, value: f32) -> f32 {
        if value.is_finite() {
            value.clamp(self.min, self.max)
        } else {
            self.default
        }
    }
}

/// Settings owned by the host for every widget, regardless of widget type.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CommonWidgetSettings {
    pub enabled: bool,
    pub order: i32,
    pub expanded_width: f32,
    pub expanded_height: f32,
    pub show_capsule_icon: bool,
}

impl CommonWidgetSettings {
    pub fn from_manifest(manifest: &WidgetManifest, order: i32) -> Self {
        let show_capsule_icon = match manifest.capabilities.capsule_icon {
            CapsuleIconSupport::None => false,
            CapsuleIconSupport::Optional { default_visible } => default_visible,
        };

        Self {
            enabled: true,
            order,
            expanded_width: manifest.layout.width.default,
            expanded_height: manifest.layout.height.default,
            show_capsule_icon,
        }
    }

    pub fn sanitize(&mut self, manifest: &WidgetManifest) {
        self.expanded_width = manifest.layout.width.clamp(self.expanded_width);
        self.expanded_height = manifest.layout.height.clamp(self.expanded_height);
        if matches!(manifest.capabilities.capsule_icon, CapsuleIconSupport::None) {
            self.show_capsule_icon = false;
        }
    }

    pub fn layout(&self) -> WidgetLayout {
        WidgetLayout {
            expanded_width: self.expanded_width,
            expanded_height: self.expanded_height,
            show_capsule_icon: self.show_capsule_icon,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct WidgetLayout {
    pub expanded_width: f32,
    pub expanded_height: f32,
    pub show_capsule_icon: bool,
}

/// A declarative setting. The host renders these generically.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingField {
    Toggle {
        key: String,
        label: String,
        #[serde(default)]
        description: String,
        default: bool,
    },
    Number {
        key: String,
        label: String,
        #[serde(default)]
        description: String,
        default: f64,
        min: f64,
        max: f64,
        #[serde(default = "default_number_step")]
        step: f64,
    },
    Text {
        key: String,
        label: String,
        #[serde(default)]
        description: String,
        default: String,
    },
    Select {
        key: String,
        label: String,
        #[serde(default)]
        description: String,
        default: String,
        options: Vec<SelectOption>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

impl SettingField {
    pub fn key(&self) -> &str {
        match self {
            Self::Toggle { key, .. }
            | Self::Number { key, .. }
            | Self::Text { key, .. }
            | Self::Select { key, .. } => key,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Toggle { label, .. }
            | Self::Number { label, .. }
            | Self::Text { label, .. }
            | Self::Select { label, .. } => label,
        }
    }

    pub fn description(&self) -> &str {
        match self {
            Self::Toggle { description, .. }
            | Self::Number { description, .. }
            | Self::Text { description, .. }
            | Self::Select { description, .. } => description,
        }
    }

    pub fn default_value(&self) -> serde_json::Value {
        match self {
            Self::Toggle { default, .. } => serde_json::Value::Bool(*default),
            Self::Number { default, .. } => serde_json::json!(default),
            Self::Text { default, .. } => serde_json::Value::String(default.clone()),
            Self::Select { default, .. } => serde_json::Value::String(default.clone()),
        }
    }

    pub fn validate(&self, value: &serde_json::Value) -> Result<(), String> {
        match self {
            Self::Toggle { .. } if value.is_boolean() => Ok(()),
            Self::Toggle { key, .. } => Err(format!("{key} must be a boolean")),
            Self::Number { key, min, max, .. } => {
                let Some(number) = value.as_f64() else {
                    return Err(format!("{key} must be a number"));
                };
                if !number.is_finite() || number < *min || number > *max {
                    return Err(format!("{key} must be between {min} and {max}"));
                }
                Ok(())
            }
            Self::Text { .. } if value.is_string() => Ok(()),
            Self::Text { key, .. } => Err(format!("{key} must be text")),
            Self::Select { key, options, .. } => {
                let Some(selected) = value.as_str() else {
                    return Err(format!("{key} must be text"));
                };
                if options.iter().any(|option| option.value == selected) {
                    Ok(())
                } else {
                    Err(format!("{key} has an unknown option: {selected}"))
                }
            }
        }
    }
}

/// Read-only settings view passed to widget code.
pub trait WidgetSettings: Send + Sync {
    fn get(&self, key: &str) -> Option<&serde_json::Value>;

    fn bool(&self, key: &str, default: bool) -> bool {
        self.get(key)
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(default)
    }

    fn f32(&self, key: &str, default: f32) -> f32 {
        self.get(key)
            .and_then(serde_json::Value::as_f64)
            .map(|value| value as f32)
            .unwrap_or(default)
    }

    fn f64(&self, key: &str, default: f64) -> f64 {
        self.get(key)
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(default)
    }

    fn string(&self, key: &str, default: &str) -> String {
        self.get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| default.to_owned())
    }
}

pub trait WidgetLogger: Send + Sync {
    fn info(&self, _widget: &WidgetId, _message: &str) {}
    fn warn(&self, _widget: &WidgetId, _message: &str) {}
    fn error(&self, _widget: &WidgetId, _message: &str) {}
}

#[derive(Debug, Default)]
pub struct NullLogger;

impl WidgetLogger for NullLogger {}

#[derive(Clone, Copy)]
pub struct WidgetContext<'a> {
    pub now: DateTime<Local>,
    pub settings: &'a dyn WidgetSettings,
    pub logger: &'a dyn WidgetLogger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderMode {
    Compact,
    Expanded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WidgetEvent {
    ButtonClicked { id: String },
    SettingsChanged,
    VisibilityChanged { visible: bool },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::rgb(235, 240, 255)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeTokens {
    pub is_dark: bool,
    pub text: Color,
    pub muted_text: Color,
    pub accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub surface: Color,
}

impl Default for ThemeTokens {
    fn default() -> Self {
        Self {
            is_dark: true,
            text: Color::rgb(240, 244, 255),
            muted_text: Color::rgb(150, 160, 185),
            accent: Color::rgb(90, 170, 255),
            success: Color::rgb(80, 220, 150),
            warning: Color::rgb(255, 190, 80),
            danger: Color::rgb(255, 100, 110),
            surface: Color::rgba(24, 28, 42, 235),
        }
    }
}

#[derive(Clone, Copy)]
pub struct RenderContext<'a> {
    pub now: DateTime<Local>,
    pub mode: RenderMode,
    pub theme: ThemeTokens,
    pub layout: WidgetLayout,
    pub settings: &'a dyn WidgetSettings,
}

/// Renderer-agnostic UI tree. A native Direct2D host and a browser preview can
/// consume exactly the same tree.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RenderNode {
    Column {
        #[serde(default)]
        spacing: f32,
        children: Vec<RenderNode>,
    },
    Row {
        #[serde(default)]
        spacing: f32,
        children: Vec<RenderNode>,
    },
    Text {
        text: String,
        #[serde(default = "default_font_size")]
        size: f32,
        #[serde(default)]
        color: Color,
        #[serde(default)]
        bold: bool,
    },
    Progress {
        value: f32,
        #[serde(default)]
        color: Color,
        #[serde(default = "default_progress_height")]
        height: f32,
    },
    Sparkline {
        values: Vec<f32>,
        #[serde(default)]
        color: Color,
    },
    Button {
        id: String,
        label: String,
    },
    Spacer {
        size: f32,
    },
    Divider,
}

/// Implement this trait in every widget crate.
pub trait Widget: Send + Sync {
    fn manifest(&self) -> WidgetManifest;

    fn settings_schema(&self) -> Vec<SettingField> {
        Vec::new()
    }

    fn update(&mut self, _ctx: &WidgetContext<'_>, _delta: Duration) {}

    fn render(&self, _ctx: &RenderContext<'_>) -> RenderNode;

    fn on_event(&mut self, _event: WidgetEvent, _ctx: &WidgetContext<'_>) {}
}

pub fn default_true() -> bool {
    true
}

pub fn default_font_size() -> f32 {
    14.0
}

pub fn default_progress_height() -> f32 {
    8.0
}

pub fn default_number_step() -> f64 {
    1.0
}
