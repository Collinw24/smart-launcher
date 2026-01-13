//! Module settings definitions.
//!
//! Modules define configurable settings that appear in Property Settings.
//!
//! Note: These types only derive Serialize since they contain `&'static str` fields
//! and are only sent to the frontend, never deserialized.

use serde::Serialize;
use serde_json::Value;

/// Option for select/multi-select settings.
#[derive(Debug, Clone, Serialize)]
pub struct SelectOption {
    /// Value stored when selected
    pub value: Value,
    /// Display label
    pub label: &'static str,
}

/// Type of setting control.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingType {
    /// Boolean toggle
    Boolean,
    /// Text input
    Text {
        #[serde(skip_serializing_if = "Option::is_none")]
        max_length: Option<usize>,
    },
    /// Number input
    Number {
        #[serde(skip_serializing_if = "Option::is_none")]
        min: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        max: Option<i64>,
    },
    /// Single-select dropdown
    Select { options: Vec<SelectOption> },
    /// Multi-select checkboxes
    MultiSelect { options: Vec<SelectOption> },
    /// Time picker
    Time,
    /// Date picker
    Date,
}

/// Definition of a module setting.
#[derive(Debug, Clone, Serialize)]
pub struct SettingDefinition {
    /// Setting key (e.g., "parking.maxVehiclesPerUnit")
    pub key: &'static str,
    /// Display label
    pub label: &'static str,
    /// Help text description
    pub description: &'static str,
    /// Type of setting control
    pub setting_type: SettingType,
    /// Default value
    pub default: Value,
}

/// Section grouping related settings.
#[derive(Debug, Clone, Serialize)]
pub struct SettingSection {
    /// Section ID
    pub id: &'static str,
    /// Section title
    pub title: &'static str,
    /// Optional description
    pub description: Option<&'static str>,
    /// Settings in this section
    pub settings: Vec<SettingDefinition>,
}
