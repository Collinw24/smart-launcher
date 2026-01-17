//! Core NLU types and data structures.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The response from parsing a natural language command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParseResponse {
    /// Human-readable interpretation of what the command does.
    pub interpretation: String,

    /// The action plan to execute.
    pub plan: ActionPlan,

    /// Confidence score (0.0 - 1.0).
    #[serde(default = "default_confidence")]
    pub confidence: f64,

    /// Warnings or notes about the interpretation.
    #[serde(default)]
    pub warnings: Vec<String>,

    /// Entities extracted from the command.
    #[serde(default)]
    pub entities: HashMap<String, serde_json::Value>,
}

fn default_confidence() -> f64 {
    0.8
}

/// A plan consisting of one or more action steps.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionPlan {
    /// The steps to execute, in order.
    pub steps: Vec<ActionStep>,
}

impl ActionPlan {
    pub fn new() -> Self {
        Self { steps: Vec::new() }
    }

    pub fn with_step(mut self, step: ActionStep) -> Self {
        self.steps.push(step);
        self
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

impl Default for ActionPlan {
    fn default() -> Self {
        Self::new()
    }
}

/// A single action step in a plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionStep {
    /// Unique identifier for this action type (e.g., "orders.create", "users.lookup").
    pub action_id: String,

    /// Human-readable name for display.
    pub action_name: String,

    /// Parameters for this action.
    #[serde(default)]
    pub params: serde_json::Value,

    /// Indices of steps this step depends on.
    #[serde(default)]
    pub depends_on: Vec<usize>,

    /// Whether this step requires confirmation.
    #[serde(default)]
    pub requires_confirmation: bool,
}

impl ActionStep {
    pub fn new(action_id: impl Into<String>, action_name: impl Into<String>) -> Self {
        Self {
            action_id: action_id.into(),
            action_name: action_name.into(),
            params: serde_json::Value::Object(Default::default()),
            depends_on: Vec::new(),
            requires_confirmation: false,
        }
    }

    pub fn with_params(mut self, params: serde_json::Value) -> Self {
        self.params = params;
        self
    }

    pub fn with_dependency(mut self, step_index: usize) -> Self {
        self.depends_on.push(step_index);
        self
    }

    pub fn requiring_confirmation(mut self) -> Self {
        self.requires_confirmation = true;
        self
    }
}

/// Progress update for a step during execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepProgress {
    pub step_index: usize,
    pub action_id: String,
    pub action_name: String,
    pub status: StepStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
}

/// Status of an action step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    Pending,
    InProgress,
    Complete,
    Failed,
    Skipped,
}

/// Result of executing an action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionResult {
    /// Whether the action succeeded.
    pub success: bool,

    /// Human-readable message about the result.
    pub message: String,

    /// Data produced by the action (for downstream steps).
    #[serde(default)]
    pub data: serde_json::Value,

    /// Side effects that occurred.
    #[serde(default)]
    pub side_effects: Vec<SideEffect>,
}

impl ActionResult {
    pub fn success(message: impl Into<String>) -> Self {
        Self {
            success: true,
            message: message.into(),
            data: serde_json::Value::Null,
            side_effects: Vec::new(),
        }
    }

    pub fn failure(message: impl Into<String>) -> Self {
        Self {
            success: false,
            message: message.into(),
            data: serde_json::Value::Null,
            side_effects: Vec::new(),
        }
    }

    pub fn with_data(mut self, data: serde_json::Value) -> Self {
        self.data = data;
        self
    }

    pub fn with_side_effect(mut self, effect: SideEffect) -> Self {
        self.side_effects.push(effect);
        self
    }
}

/// A side effect that occurred during action execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideEffect {
    /// Type of side effect (e.g., "notification_sent", "record_created").
    pub effect_type: String,

    /// Description of the side effect.
    pub description: String,

    /// Data related to the side effect.
    #[serde(default)]
    pub data: serde_json::Value,
}

/// Context available during action execution.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionContext {
    /// The scope/tenant ID.
    pub scope_id: String,

    /// User ID performing the action.
    pub user_id: String,

    /// User's role for permission checking.
    pub user_role: String,

    /// Results from previous steps (keyed by step index).
    #[serde(default)]
    pub step_results: HashMap<String, serde_json::Value>,

    /// Additional context data.
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

impl ExecutionContext {
    pub fn new(
        scope_id: impl Into<String>,
        user_id: impl Into<String>,
        user_role: impl Into<String>,
    ) -> Self {
        Self {
            scope_id: scope_id.into(),
            user_id: user_id.into(),
            user_role: user_role.into(),
            step_results: HashMap::new(),
            metadata: HashMap::new(),
        }
    }

    pub fn with_metadata(mut self, key: impl Into<String>, value: serde_json::Value) -> Self {
        self.metadata.insert(key.into(), value);
        self
    }

    /// Get result from a previous step.
    pub fn get_step_result(&self, step_index: usize) -> Option<&serde_json::Value> {
        self.step_results.get(&step_index.to_string())
    }

    /// Store result from a step.
    pub fn store_step_result(&mut self, step_index: usize, result: serde_json::Value) {
        self.step_results.insert(step_index.to_string(), result);
    }
}

/// Parameter definition for an action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParamDefinition {
    pub name: String,
    pub param_type: ParamType,
    pub required: bool,
    pub description: String,
    #[serde(default)]
    pub default_value: Option<serde_json::Value>,
}

/// Types of parameters actions can accept.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamType {
    String,
    Integer,
    Float,
    Boolean,
    Date,
    DateTime,
    EntityRef { entity_type: String },
    Enum { options: Vec<String> },
    Array { item_type: Box<ParamType> },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_action_step_builder() {
        let step = ActionStep::new("orders.create", "Create Order")
            .with_params(serde_json::json!({"customer_id": "123"}))
            .requiring_confirmation();

        assert_eq!(step.action_id, "orders.create");
        assert!(step.requires_confirmation);
    }

    #[test]
    fn test_action_result() {
        let result = ActionResult::success("Order created")
            .with_data(serde_json::json!({"order_id": "456"}));

        assert!(result.success);
        assert_eq!(result.data["order_id"], "456");
    }

    #[test]
    fn test_execution_context() {
        let mut ctx = ExecutionContext::new("tenant_1", "user_1", "admin");
        ctx.store_step_result(0, serde_json::json!({"id": "123"}));

        assert_eq!(ctx.get_step_result(0).unwrap()["id"], "123");
        assert!(ctx.get_step_result(1).is_none());
    }
}
