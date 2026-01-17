//! Settings search for the Smart Launcher.
//!
//! Provides searchable settings that can be discovered via the launcher.
//! Settings are defined statically and matched against user queries.

use std::collections::HashMap;

use serde::Serialize;

use crate::search::SearchResult;

/// A searchable setting for the launcher.
#[derive(Debug, Clone, Serialize)]
pub struct SearchableSetting {
    /// Unique key (e.g., "parking.replacementFee")
    pub key: &'static str,
    /// Display label
    pub label: &'static str,
    /// Description text
    pub description: &'static str,
    /// Search keywords
    pub keywords: &'static [&'static str],
    /// Module ID
    pub module_id: &'static str,
    /// Module display name
    pub module_name: &'static str,
    /// Section ID
    pub section_id: &'static str,
    /// Section title
    pub section_title: &'static str,
    /// Link to settings page
    pub href: &'static str,
}

/// All searchable settings.
/// These mirror the TypeScript definitions in src/lib/settings/searchable-settings.ts
static SEARCHABLE_SETTINGS: &[SearchableSetting] = &[
    // Property settings
    SearchableSetting {
        key: "property.name",
        label: "Property Name",
        description: "The display name for this property",
        keywords: &["name", "title", "property"],
        module_id: "property",
        module_name: "Property",
        section_id: "property-info",
        section_title: "Property Information",
        href: "/settings#property.name",
    },
    SearchableSetting {
        key: "property.address",
        label: "Property Address",
        description: "Physical address of the property",
        keywords: &["address", "location", "street"],
        module_id: "property",
        module_name: "Property",
        section_id: "property-info",
        section_title: "Property Information",
        href: "/settings#property.address",
    },
    SearchableSetting {
        key: "property.timezone",
        label: "Timezone",
        description: "Used for scheduling and time displays",
        keywords: &["timezone", "time", "zone", "clock"],
        module_id: "property",
        module_name: "Property",
        section_id: "property-info",
        section_title: "Property Information",
        href: "/settings#property.timezone",
    },
    SearchableSetting {
        key: "property.defaultPassAllocation",
        label: "Default Passes per Unit",
        description: "How many parking passes each unit receives by default",
        keywords: &["passes", "allocation", "default", "parking"],
        module_id: "property",
        module_name: "Property",
        section_id: "property-info",
        section_title: "Property Information",
        href: "/settings#property.defaultPassAllocation",
    },
    // Parking settings
    SearchableSetting {
        key: "parking.replacementFee",
        label: "Replacement Fee",
        description: "Amount charged when a pass is replaced",
        keywords: &["replacement", "fee", "cost", "charge", "pass"],
        module_id: "parking",
        module_name: "Parking & Access",
        section_id: "pass-settings",
        section_title: "Pass Settings",
        href: "/settings#parking.replacementFee",
    },
    SearchableSetting {
        key: "parking.guestPassPolicy.defaultDurationHours",
        label: "Guest Pass Duration",
        description: "How long guest passes are valid by default",
        keywords: &["guest", "duration", "hours", "time", "valid"],
        module_id: "parking",
        module_name: "Parking & Access",
        section_id: "guest-passes",
        section_title: "Guest Passes",
        href: "/settings#parking.guestPassPolicy.defaultDurationHours",
    },
    SearchableSetting {
        key: "parking.guestPassPolicy.maxActivePerUnit",
        label: "Max Guests per Unit",
        description: "Maximum number of active guest passes per unit",
        keywords: &["max", "guests", "limit", "active", "unit"],
        module_id: "parking",
        module_name: "Parking & Access",
        section_id: "guest-passes",
        section_title: "Guest Passes",
        href: "/settings#parking.guestPassPolicy.maxActivePerUnit",
    },
    SearchableSetting {
        key: "parking.guestPassPolicy.allowSelfService",
        label: "Guest Self-Service",
        description: "Let residents issue guest passes without approval",
        keywords: &["self-service", "residents", "issue", "guest", "approval"],
        module_id: "parking",
        module_name: "Parking & Access",
        section_id: "guest-passes",
        section_title: "Guest Passes",
        href: "/settings#parking.guestPassPolicy.allowSelfService",
    },
    // Team settings
    SearchableSetting {
        key: "team.members",
        label: "Team Members",
        description: "Manage staff and their permissions",
        keywords: &["team", "staff", "members", "users", "permissions"],
        module_id: "team",
        module_name: "Team",
        section_id: "team-management",
        section_title: "Team Management",
        href: "/team",
    },
    SearchableSetting {
        key: "team.roles",
        label: "Roles & Permissions",
        description: "Configure access levels for team members",
        keywords: &["roles", "permissions", "access", "admin"],
        module_id: "team",
        module_name: "Team",
        section_id: "team-management",
        section_title: "Team Management",
        href: "/team#roles",
    },
];

/// Search settings by query string.
/// Returns settings that match the query in label, description, or keywords.
pub fn search_settings(query: &str, limit: usize) -> Vec<SearchResult> {
    let query_lower = query.to_lowercase();

    SEARCHABLE_SETTINGS
        .iter()
        .filter(|setting| {
            // Check label
            if setting.label.to_lowercase().contains(&query_lower) {
                return true;
            }
            // Check description
            if setting.description.to_lowercase().contains(&query_lower) {
                return true;
            }
            // Check section title
            if setting.section_title.to_lowercase().contains(&query_lower) {
                return true;
            }
            // Check module name
            if setting.module_name.to_lowercase().contains(&query_lower) {
                return true;
            }
            // Check keywords
            setting
                .keywords
                .iter()
                .any(|kw| kw.to_lowercase().contains(&query_lower))
        })
        .take(limit)
        .map(|setting| SearchResult {
            id: format!("setting:{}", setting.key),
            entity_type: "setting".to_string(),
            title: setting.label.to_string(),
            subtitle: Some(format!(
                "{} > {}",
                setting.module_name, setting.section_title
            )),
            icon: "settings".to_string(),
            href: setting.href.to_string(),
            score: 0.8,
            match_reason: Some("contains".to_string()),
            deep_paths: vec![],
            context_hint: None,
            metadata: HashMap::new(),
        })
        .collect()
}

/// Get all searchable settings.
pub fn get_all_settings() -> &'static [SearchableSetting] {
    SEARCHABLE_SETTINGS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_settings_by_label() {
        let results = search_settings("replacement", 10);
        assert!(!results.is_empty());
        assert!(results[0].title.to_lowercase().contains("replacement"));
    }

    #[test]
    fn test_search_settings_by_keyword() {
        let results = search_settings("timezone", 10);
        assert!(!results.is_empty());
    }

    #[test]
    fn test_search_settings_case_insensitive() {
        let results = search_settings("GUEST", 10);
        assert!(!results.is_empty());
    }
}
