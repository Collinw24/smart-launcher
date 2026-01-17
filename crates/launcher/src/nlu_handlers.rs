//! NLU (Natural Language Understanding) handlers for the launcher.
//!
//! These handlers provide HTTP endpoints for parsing natural language commands
//! and executing action plans.
//!
//! ## Integration
//!
//! To enable NLU, you need to:
//! 1. Register an LLM provider with the ProviderRegistry
//! 2. Register actions with the ActionRegistry
//! 3. Call `create_state_with_nlu` instead of `create_state`
//!
//! ```ignore
//! use nlu::{ProviderRegistry, ActionRegistry};
//!
//! let mut providers = ProviderRegistry::new();
//! providers.register(Arc::new(MyLlmProvider::new()));
//!
//! let mut actions = ActionRegistry::new();
//! actions.register(Arc::new(CreateOrderAction));
//!
//! let state = create_state_with_nlu(pool, registry, providers, actions).await;
//! ```

use axum::{extract::State, response::IntoResponse, Extension, Json};
use nlu::{
    ActionPlan, ActionRegistry, ExecutionContext, ParseResponse, ProviderRegistry, StepProgress,
    StepStatus,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::error::LauncherError;
use crate::handlers::CurrentUser;
use crate::LauncherState;

/// NLU-enabled launcher state.
#[derive(Clone)]
pub struct NluState {
    pub providers: Arc<ProviderRegistry>,
    pub actions: Arc<ActionRegistry>,
}

impl Default for NluState {
    fn default() -> Self {
        Self {
            providers: Arc::new(ProviderRegistry::new()),
            actions: Arc::new(ActionRegistry::new()),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ParseCommandRequest {
    pub command: String,
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
}

#[derive(Debug, Serialize)]
pub struct ParseCommandResponse {
    pub parsed: ParseResponse,
    pub available_actions: Vec<ActionInfo>,
}

#[derive(Debug, Serialize)]
pub struct ActionInfo {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
pub struct ExecutePlanRequest {
    pub plan: ActionPlan,
    #[serde(alias = "property_id", alias = "org_id", alias = "tenant_id")]
    pub scope_id: String,
}

#[derive(Debug, Serialize)]
pub struct ExecutePlanResponse {
    pub success: bool,
    pub steps: Vec<StepProgress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Build the NLU prompt for parsing commands.
fn build_parse_prompt(actions: &ActionRegistry) -> String {
    let action_list: Vec<String> = actions
        .list()
        .iter()
        .filter_map(|id| {
            actions.get(id).map(|a| {
                format!(
                    "- {}: {} (params: {:?})",
                    a.id(),
                    a.description(),
                    a.required_params()
                        .iter()
                        .map(|p| p.name.as_str())
                        .collect::<Vec<_>>()
                )
            })
        })
        .collect();

    format!(
        r#"You are a command parser for a business application. Parse the user's natural language command into an action plan.

Available actions:
{}

Respond with JSON in this format:
{{
  "interpretation": "Human-readable description of what the command does",
  "confidence": 0.0-1.0,
  "plan": {{
    "steps": [
      {{
        "action_id": "action.name",
        "action_name": "Human Name",
        "params": {{ "key": "value" }},
        "requires_confirmation": true/false
      }}
    ]
  }},
  "warnings": ["any warnings"],
  "entities": {{ "extracted entity references" }}
}}

Only use actions from the available list. If no action matches, return an empty plan with a warning."#,
        action_list.join("\n")
    )
}

/// POST /api/launcher/nlu/parse - Parse a natural language command.
pub async fn parse_command(
    State(_state): State<LauncherState>,
    Extension(nlu): Extension<NluState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<ParseCommandRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&req.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    let provider = nlu
        .providers
        .default()
        .ok_or_else(|| LauncherError::Internal("No LLM provider configured".to_string()))?;

    let prompt = build_parse_prompt(&nlu.actions);
    let parsed = provider
        .parse_command(&prompt, &req.command)
        .await
        .map_err(|e| LauncherError::Internal(format!("Parse failed: {}", e)))?;

    let available_actions: Vec<ActionInfo> = nlu
        .actions
        .list()
        .iter()
        .filter_map(|id| {
            nlu.actions.get(id).map(|a| ActionInfo {
                id: a.id().to_string(),
                name: a.name().to_string(),
                description: a.description().to_string(),
            })
        })
        .collect();

    Ok(Json(ParseCommandResponse {
        parsed,
        available_actions,
    }))
}

/// POST /api/launcher/nlu/execute - Execute an action plan.
pub async fn execute_plan(
    State(state): State<LauncherState>,
    Extension(nlu): Extension<NluState>,
    Extension(user): Extension<CurrentUser>,
    Json(req): Json<ExecutePlanRequest>,
) -> Result<impl IntoResponse, LauncherError> {
    if !user.has_scope_access(&req.scope_id) {
        return Err(LauncherError::Forbidden);
    }

    let mut context = ExecutionContext::new(&req.scope_id, user.id.to_string(), &user.role);

    let mut progress: Vec<StepProgress> = Vec::new();

    for (idx, step) in req.plan.steps.iter().enumerate() {
        let step_progress = StepProgress {
            step_index: idx,
            action_id: step.action_id.clone(),
            action_name: step.action_name.clone(),
            status: StepStatus::InProgress,
            message: None,
            result: None,
        };
        progress.push(step_progress);

        let action = match nlu.actions.get(&step.action_id) {
            Some(a) => a,
            None => {
                progress[idx].status = StepStatus::Failed;
                progress[idx].message = Some(format!("Action not found: {}", step.action_id));
                return Ok(Json(ExecutePlanResponse {
                    success: false,
                    steps: progress,
                    error: Some(format!("Action not found: {}", step.action_id)),
                }));
            }
        };

        // Validate params
        if let Err(e) = action.validate_params(&step.params) {
            progress[idx].status = StepStatus::Failed;
            progress[idx].message = Some(e.to_string());
            return Ok(Json(ExecutePlanResponse {
                success: false,
                steps: progress,
                error: Some(e.to_string()),
            }));
        }

        // Check permissions
        if let Err(e) = action.check_permissions(&context) {
            progress[idx].status = StepStatus::Failed;
            progress[idx].message = Some(e.to_string());
            return Ok(Json(ExecutePlanResponse {
                success: false,
                steps: progress,
                error: Some(format!("Permission denied: {}", e)),
            }));
        }

        // Execute
        match action.execute(&step.params, &context, &state.pool).await {
            Ok(result) => {
                progress[idx].status = if result.success {
                    StepStatus::Complete
                } else {
                    StepStatus::Failed
                };
                progress[idx].message = Some(result.message.clone());
                progress[idx].result = Some(result.data.clone());

                // Store for dependent steps
                context.store_step_result(idx, result.data);
            }
            Err(e) => {
                progress[idx].status = StepStatus::Failed;
                progress[idx].message = Some(e.to_string());
                return Ok(Json(ExecutePlanResponse {
                    success: false,
                    steps: progress,
                    error: Some(e.to_string()),
                }));
            }
        }
    }

    let all_success = progress.iter().all(|p| p.status == StepStatus::Complete);

    Ok(Json(ExecutePlanResponse {
        success: all_success,
        steps: progress,
        error: None,
    }))
}

/// GET /api/launcher/nlu/actions - List available NLU actions.
pub async fn list_actions(
    Extension(nlu): Extension<NluState>,
    Extension(_user): Extension<CurrentUser>,
) -> Result<impl IntoResponse, LauncherError> {
    let actions: Vec<ActionInfo> = nlu
        .actions
        .list()
        .iter()
        .filter_map(|id| {
            nlu.actions.get(id).map(|a| ActionInfo {
                id: a.id().to_string(),
                name: a.name().to_string(),
                description: a.description().to_string(),
            })
        })
        .collect();

    Ok(Json(actions))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nlu_state_default() {
        let state = NluState::default();
        assert!(state.actions.list().is_empty());
        assert!(state.providers.list().is_empty());
    }
}
