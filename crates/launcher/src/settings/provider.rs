//! Settings provider trait for pluggable settings.

use super::SearchableSetting;
use std::fmt::Debug;

/// Trait for modules to provide searchable settings.
///
/// Implement this trait to register your module's settings with the launcher.
/// Settings will be searchable via the command palette.
///
/// # Example
///
/// ```ignore
/// use launcher::settings::{SettingsProvider, SearchableSetting};
///
/// #[derive(Debug)]
/// pub struct MyModuleSettings;
///
/// impl SettingsProvider for MyModuleSettings {
///     fn module_id(&self) -> &'static str {
///         "my_module"
///     }
///
///     fn settings(&self) -> &[SearchableSetting] {
///         &MY_SETTINGS
///     }
/// }
///
/// static MY_SETTINGS: &[SearchableSetting] = &[
///     SearchableSetting {
///         key: "my_module.setting1",
///         label: "My Setting",
///         description: "Configure my feature",
///         keywords: &["setting", "config"],
///         module_id: "my_module",
///         module_name: "My Module",
///         section_id: "general",
///         section_title: "General",
///         href: "/settings#my_module.setting1",
///     },
/// ];
/// ```
pub trait SettingsProvider: Send + Sync + Debug {
    /// Unique identifier for the module providing these settings.
    fn module_id(&self) -> &'static str;

    /// List of searchable settings provided by this module.
    fn settings(&self) -> &[SearchableSetting];
}
