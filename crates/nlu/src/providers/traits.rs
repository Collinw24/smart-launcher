//! Core traits and types for LLM providers.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{NluError, NluResult};
use crate::types::ParseResponse;

/// A message in the conversation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

impl Message {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: content.into(),
        }
    }

    pub fn assistant(content: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.into(),
        }
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: content.into(),
        }
    }
}

/// Request to complete a conversation.
#[derive(Debug, Clone)]
pub struct CompletionRequest {
    pub system_prompt: String,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
    pub temperature: f32,
    pub json_mode: bool,
}

impl Default for CompletionRequest {
    fn default() -> Self {
        Self {
            system_prompt: String::new(),
            messages: Vec::new(),
            max_tokens: 2048,
            temperature: 0.0,
            json_mode: false,
        }
    }
}

impl CompletionRequest {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_system(mut self, prompt: impl Into<String>) -> Self {
        self.system_prompt = prompt.into();
        self
    }

    pub fn with_message(mut self, message: Message) -> Self {
        self.messages.push(message);
        self
    }

    pub fn with_user_message(mut self, content: impl Into<String>) -> Self {
        self.messages.push(Message::user(content));
        self
    }

    pub fn with_max_tokens(mut self, tokens: u32) -> Self {
        self.max_tokens = tokens;
        self
    }

    pub fn with_temperature(mut self, temp: f32) -> Self {
        self.temperature = temp;
        self
    }

    pub fn with_json_mode(mut self, enabled: bool) -> Self {
        self.json_mode = enabled;
        self
    }
}

/// Token usage information.
#[derive(Debug, Clone, Default)]
pub struct TokenUsage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

impl TokenUsage {
    pub fn total(&self) -> u32 {
        self.input_tokens + self.output_tokens
    }
}

/// Response from a completion request.
#[derive(Debug, Clone)]
pub struct CompletionResponse {
    pub content: String,
    pub usage: TokenUsage,
    pub latency_ms: u64,
}

/// Trait that all LLM providers must implement.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Unique identifier for this provider.
    fn provider_id(&self) -> &'static str;

    /// Display name for this provider.
    fn display_name(&self) -> &'static str;

    /// Complete a conversation and return raw text.
    async fn complete(&self, request: CompletionRequest) -> NluResult<CompletionResponse>;

    /// Parse a command using this provider.
    ///
    /// Default implementation uses complete() and extracts JSON.
    async fn parse_command(
        &self,
        system_prompt: &str,
        user_message: &str,
    ) -> NluResult<ParseResponse> {
        let request = CompletionRequest {
            system_prompt: system_prompt.to_string(),
            messages: vec![Message::user(user_message)],
            max_tokens: 2048,
            temperature: 0.0,
            json_mode: true,
        };

        let response = self.complete(request).await?;

        // Parse JSON from response
        let json_str = extract_json(&response.content)?;
        let parsed: ParseResponse = serde_json::from_str(&json_str).map_err(|e| {
            tracing::error!(error = %e, response = %response.content, "Failed to parse LLM response");
            NluError::ParseError(format!("Invalid JSON from LLM: {}", e))
        })?;

        Ok(parsed)
    }

    /// Whether this provider supports native JSON mode.
    fn supports_json_mode(&self) -> bool {
        false
    }

    /// Whether this provider supports tool/function calling.
    fn supports_tool_use(&self) -> bool {
        false
    }

    /// Maximum context window size in tokens.
    fn max_context_tokens(&self) -> usize {
        128_000
    }
}

/// Extract JSON from text that might be wrapped in markdown code blocks.
pub fn extract_json(text: &str) -> NluResult<String> {
    let trimmed = text.trim();

    // Try to find JSON in code blocks first
    if let Some(start) = trimmed.find("```json") {
        if let Some(end) = trimmed[start + 7..].find("```") {
            return Ok(trimmed[start + 7..start + 7 + end].trim().to_string());
        }
    }

    // Try generic code blocks
    if let Some(start) = trimmed.find("```") {
        let after_start = start + 3;
        let content_start = trimmed[after_start..]
            .find('\n')
            .map(|i| after_start + i + 1)
            .unwrap_or(after_start);

        if let Some(end) = trimmed[content_start..].find("```") {
            return Ok(trimmed[content_start..content_start + end]
                .trim()
                .to_string());
        }
    }

    // If no code blocks, assume the entire response is JSON
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return Ok(trimmed.to_string());
    }

    Err(NluError::ParseError(
        "Could not extract JSON from LLM response".to_string(),
    ))
}

/// Registry for managing multiple LLM providers.
pub struct ProviderRegistry {
    providers: HashMap<String, Arc<dyn LlmProvider>>,
    default_provider: String,
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
            default_provider: "claude".to_string(),
        }
    }

    pub fn register(&mut self, provider: Arc<dyn LlmProvider>) {
        let id = provider.provider_id().to_string();
        tracing::debug!(provider_id = %id, "Registering LLM provider");
        self.providers.insert(id, provider);
    }

    pub fn set_default(&mut self, provider_id: &str) {
        self.default_provider = provider_id.to_string();
    }

    pub fn get(&self, provider_id: &str) -> Option<Arc<dyn LlmProvider>> {
        self.providers.get(provider_id).cloned()
    }

    pub fn default(&self) -> Option<Arc<dyn LlmProvider>> {
        self.providers.get(&self.default_provider).cloned()
    }

    pub fn list(&self) -> Vec<&str> {
        self.providers.keys().map(|s| s.as_str()).collect()
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_json_code_block() {
        let text = r#"Here's the response:

```json
{
  "interpretation": "Test",
  "plan": { "steps": [] }
}
```

Done."#;

        let result = extract_json(text).unwrap();
        assert!(result.contains("interpretation"));
    }

    #[test]
    fn test_extract_json_raw() {
        let text = r#"{"interpretation": "test", "plan": {"steps": []}}"#;
        let result = extract_json(text).unwrap();
        assert_eq!(result, text);
    }

    #[test]
    fn test_completion_request_builder() {
        let request = CompletionRequest::new()
            .with_system("You are a helpful assistant")
            .with_user_message("Hello")
            .with_max_tokens(1000)
            .with_temperature(0.7);

        assert_eq!(request.max_tokens, 1000);
        assert_eq!(request.temperature, 0.7);
        assert_eq!(request.messages.len(), 1);
    }
}
