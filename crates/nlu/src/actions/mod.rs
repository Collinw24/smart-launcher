//! Action execution framework.
//!
//! Actions are the executable units of an NLU plan. Each action implements
//! the `ActionExecutor` trait and is registered with the `ActionRegistry`.
//!
//! ## Implementing an Action
//!
//! ```ignore
//! use nlu::actions::{ActionExecutor, ActionRegistry};
//! use nlu::types::{ActionResult, ExecutionContext, ParamDefinition};
//!
//! pub struct CreateOrderAction;
//!
//! #[async_trait]
//! impl ActionExecutor for CreateOrderAction {
//!     fn id(&self) -> &'static str { "orders.create" }
//!     fn name(&self) -> &'static str { "Create Order" }
//!     fn description(&self) -> &'static str { "Creates a new order" }
//!
//!     fn required_params(&self) -> Vec<ParamDefinition> {
//!         vec![
//!             ParamDefinition {
//!                 name: "customer_id".into(),
//!                 param_type: ParamType::String,
//!                 required: true,
//!                 description: "Customer ID".into(),
//!                 default_value: None,
//!             }
//!         ]
//!     }
//!
//!     async fn execute(
//!         &self,
//!         params: &serde_json::Value,
//!         context: &ExecutionContext,
//!         pool: &PgPool,
//!     ) -> NluResult<ActionResult> {
//!         // Your implementation
//!         Ok(ActionResult::success("Order created"))
//!     }
//! }
//! ```

use async_trait::async_trait;
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::NluResult;
use crate::types::{ActionResult, ExecutionContext, ParamDefinition};

/// Trait for executable actions.
#[async_trait]
pub trait ActionExecutor: Send + Sync {
    /// Unique identifier for this action (e.g., "orders.create").
    fn id(&self) -> &'static str;

    /// Human-readable name.
    fn name(&self) -> &'static str;

    /// Description of what this action does.
    fn description(&self) -> &'static str;

    /// Parameters this action requires.
    fn required_params(&self) -> Vec<ParamDefinition>;

    /// Permissions required to execute this action.
    fn required_permissions(&self) -> Vec<&'static str> {
        vec![]
    }

    /// Execute the action.
    async fn execute(
        &self,
        params: &serde_json::Value,
        context: &ExecutionContext,
        pool: &PgPool,
    ) -> NluResult<ActionResult>;

    /// Validate parameters before execution.
    fn validate_params(&self, params: &serde_json::Value) -> NluResult<()> {
        for param in self.required_params() {
            if param.required && params.get(&param.name).is_none() {
                return Err(crate::error::NluError::InvalidParams(format!(
                    "Missing required parameter: {}",
                    param.name
                )));
            }
        }
        Ok(())
    }

    /// Check if the user has permission to execute this action.
    fn check_permissions(&self, context: &ExecutionContext) -> NluResult<()> {
        // Default implementation - override for custom permission logic
        let _ = context;
        Ok(())
    }

    /// Whether this action modifies data (for confirmation prompts).
    fn is_mutating(&self) -> bool {
        true
    }

    /// Whether this action can be undone.
    fn is_reversible(&self) -> bool {
        false
    }
}

/// Registry for managing actions.
pub struct ActionRegistry {
    actions: HashMap<String, Arc<dyn ActionExecutor>>,
}

impl ActionRegistry {
    pub fn new() -> Self {
        Self {
            actions: HashMap::new(),
        }
    }

    /// Register an action.
    pub fn register(&mut self, action: Arc<dyn ActionExecutor>) {
        let id = action.id().to_string();
        tracing::debug!(action_id = %id, "Registering action");
        self.actions.insert(id, action);
    }

    /// Get an action by ID.
    pub fn get(&self, action_id: &str) -> Option<Arc<dyn ActionExecutor>> {
        self.actions.get(action_id).cloned()
    }

    /// List all registered action IDs.
    pub fn list(&self) -> Vec<&str> {
        self.actions.keys().map(|s| s.as_str()).collect()
    }

    /// Get all actions in a category (e.g., "orders.*").
    pub fn in_category(&self, prefix: &str) -> Vec<Arc<dyn ActionExecutor>> {
        self.actions
            .iter()
            .filter(|(id, _)| id.starts_with(prefix))
            .map(|(_, action)| action.clone())
            .collect()
    }

    /// Check if an action exists.
    pub fn has(&self, action_id: &str) -> bool {
        self.actions.contains_key(action_id)
    }
}

impl Default for ActionRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ParamType;

    struct MockAction;

    #[async_trait]
    impl ActionExecutor for MockAction {
        fn id(&self) -> &'static str {
            "test.mock"
        }

        fn name(&self) -> &'static str {
            "Mock Action"
        }

        fn description(&self) -> &'static str {
            "A test action"
        }

        fn required_params(&self) -> Vec<ParamDefinition> {
            vec![ParamDefinition {
                name: "value".into(),
                param_type: ParamType::String,
                required: true,
                description: "Test value".into(),
                default_value: None,
            }]
        }

        async fn execute(
            &self,
            _params: &serde_json::Value,
            _context: &ExecutionContext,
            _pool: &PgPool,
        ) -> NluResult<ActionResult> {
            Ok(ActionResult::success("Done"))
        }
    }

    #[test]
    fn test_action_registry() {
        let mut registry = ActionRegistry::new();
        registry.register(Arc::new(MockAction));

        assert!(registry.has("test.mock"));
        assert!(!registry.has("test.other"));

        let action = registry.get("test.mock").unwrap();
        assert_eq!(action.name(), "Mock Action");
    }

    #[test]
    fn test_param_validation() {
        let action = MockAction;

        // Missing required param
        let result = action.validate_params(&serde_json::json!({}));
        assert!(result.is_err());

        // With required param
        let result = action.validate_params(&serde_json::json!({"value": "test"}));
        assert!(result.is_ok());
    }
}
