//! CRM-specific searchable settings.
//!
//! This file demonstrates how to implement the `SettingsProvider` trait
//! for domain-specific settings. These settings are specific to property
//! management CRM use cases.

use launcher::settings::{SearchableSetting, SettingsProvider};

#[derive(Debug)]
pub struct CrmSettingsProvider;

impl SettingsProvider for CrmSettingsProvider {
    fn module_id(&self) -> &'static str {
        "crm"
    }

    fn settings(&self) -> &[SearchableSetting] {
        CRM_SETTINGS
    }
}

static CRM_SETTINGS: &[SearchableSetting] = &[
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
