//! NLU (Natural Language Understanding) Framework
//!
//! A flexible framework for building AI-powered command interfaces.
//! Parse natural language into action plans and execute them.
//!
//! ## Features
//!
//! - **LLM Provider Abstraction**: Swap between Claude, OpenAI, Ollama, etc.
//! - **Action Framework**: Define executable actions with typed parameters
//! - **Plan Execution**: Execute multi-step plans with dependency resolution
//! - **Streaming Progress**: Real-time execution status updates
//!
//! ## Quick Start
//!
//! ```ignore
//! use nlu::{ActionRegistry, ProviderRegistry, NluEngine};
//!
//! // 1. Set up your LLM provider
//! let mut providers = ProviderRegistry::new();
//! providers.register(Arc::new(ClaudeProvider::new(api_key)));
//!
//! // 2. Register your actions
//! let mut actions = ActionRegistry::new();
//! actions.register(Arc::new(CreateOrderAction));
//! actions.register(Arc::new(LookupCustomerAction));
//!
//! // 3. Create the engine
//! let engine = NluEngine::new(providers, actions);
//!
//! // 4. Parse and execute commands
//! let parsed = engine.parse("Create an order for customer John Doe").await?;
//! let results = engine.execute(parsed.plan, context).await?;
//! ```
//!
//! ## Architecture
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                        NLU Engine                           │
//! ├─────────────────────────────────────────────────────────────┤
//! │  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐  │
//! │  │   Provider   │  │    Action    │  │     Executor     │  │
//! │  │   Registry   │  │   Registry   │  │    (Planner)     │  │
//! │  └──────────────┘  └──────────────┘  └──────────────────┘  │
//! │         │                  │                   │            │
//! │         ▼                  ▼                   ▼            │
//! │  ┌──────────────┐  ┌──────────────┐  ┌──────────────────┐  │
//! │  │ Claude/GPT/  │  │ Your Custom  │  │  Step-by-Step    │  │
//! │  │   Ollama     │  │   Actions    │  │   Execution      │  │
//! │  └──────────────┘  └──────────────┘  └──────────────────┘  │
//! └─────────────────────────────────────────────────────────────┘
//! ```

pub mod actions;
pub mod error;
pub mod providers;
pub mod types;

pub use actions::{ActionExecutor, ActionRegistry};
pub use error::{NluError, NluResult};
pub use providers::{
    CompletionRequest, CompletionResponse, LlmProvider, Message, ProviderRegistry, TokenUsage,
};
pub use types::{
    ActionPlan, ActionResult, ActionStep, ExecutionContext, ParamDefinition, ParamType,
    ParseResponse, SideEffect, StepProgress, StepStatus,
};
