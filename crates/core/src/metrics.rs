//! Metric and KPI definitions.
//!
//! Modules define their metrics and how they're computed.
//!
//! Note: Definition types with `&'static str` fields only derive Serialize.

use serde::Serialize;

/// Type of metric value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MetricType {
    /// Integer count
    Count,
    /// Percentage (0-100)
    Percentage,
    /// Currency amount
    Currency,
    /// Duration in seconds
    Duration,
    /// Decimal value
    Decimal,
}

/// How a metric is computed.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MetricComputation {
    /// Direct SQL query (must accept $1 as property_id)
    Sql { query: &'static str },
    /// Count of events in a time window
    EventCount {
        event: &'static str,
        window: &'static str,
    },
    /// Computed from other metrics
    Formula {
        expression: &'static str,
        dependencies: Vec<&'static str>,
    },
}

/// Definition of a metric or KPI.
#[derive(Debug, Clone, Serialize)]
pub struct MetricDefinition {
    /// Unique metric ID (e.g., "parking.total-permits")
    pub id: &'static str,
    /// Display name
    pub name: &'static str,
    /// Description
    pub description: &'static str,
    /// Type of value
    pub metric_type: MetricType,
    /// How to compute the value
    pub computation: MetricComputation,
}
