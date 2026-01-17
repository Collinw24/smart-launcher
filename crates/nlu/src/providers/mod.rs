//! LLM Provider abstraction layer.
//!
//! This module provides a unified interface for different LLM providers
//! (Claude, OpenAI, Ollama, etc.).
//!
//! ## Implementing a Provider
//!
//! ```ignore
//! use nlu::providers::{LlmProvider, CompletionRequest, CompletionResponse};
//!
//! pub struct MyProvider {
//!     api_key: String,
//! }
//!
//! #[async_trait]
//! impl LlmProvider for MyProvider {
//!     fn provider_id(&self) -> &'static str { "my_provider" }
//!     fn display_name(&self) -> &'static str { "My LLM" }
//!
//!     async fn complete(&self, request: CompletionRequest) -> NluResult<CompletionResponse> {
//!         // Call your LLM API
//!         todo!()
//!     }
//! }
//! ```

mod traits;

pub use traits::*;
