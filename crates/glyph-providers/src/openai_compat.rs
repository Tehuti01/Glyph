// openai_compat.rs — Shared OpenAI-compatible API adapter
//
// Used for OpenRouter, Nebius, and any provider that implements the
// OpenAI Chat Completions API with SSE streaming (data: [DONE] terminator).
// This is a v0.1 stub: the struct and trait impl compile, but the
// streaming body is left as todo!() for now.

use std::pin::Pin;

use anyhow::Result;
use async_trait::async_trait;
use futures_util::Stream;
use reqwest::Client;

use crate::Provider;
use crate::types::*;

/// Provider adapter for OpenAI-compatible APIs (OpenRouter, Nebius, etc.).
#[derive(Debug, Clone)]
pub struct OpenAICompatProvider {
    client: Client,
    api_key: String,
    base_url: String,
    provider_id: String,
}

impl OpenAICompatProvider {
    /// Create a new OpenAI-compatible provider.
    ///
    /// # Arguments
    /// * `provider_id` — Identifier like "openrouter" or "nebius"
    /// * `base_url` — API base URL (e.g. "https://openrouter.ai/api")
    /// * `api_key` — Bearer token for authentication
    pub fn new(provider_id: String, base_url: String, api_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
            base_url,
            provider_id,
        }
    }

    /// Serialize our generic messages into OpenAI chat completions format.
    ///
    /// OpenAI expects:
    /// ```json
    /// [{ "role": "user", "content": "..." }]
    /// ```
    /// or with content blocks:
    /// ```json
    /// [{ "role": "user", "content": [{ "type": "text", "text": "..." }] }]
    /// ```
    #[allow(dead_code)]
    fn serialize_messages(
        messages: &[ChatMessage],
        system: Option<&str>,
    ) -> Vec<serde_json::Value> {
        let mut result = Vec::new();

        // System message goes first in OpenAI format.
        if let Some(system_text) = system {
            result.push(serde_json::json!({
                "role": "system",
                "content": system_text,
            }));
        }

        for msg in messages {
            if msg.role == Role::System {
                continue; // already handled above
            }

            let role = match msg.role {
                Role::User => "user",
                Role::Assistant => "assistant",
                Role::System => "system",
            };

            // If only one text block, use simple string content.
            // Otherwise use the array format.
            if msg.content.len() == 1 {
                if let ContentBlock::Text { ref text } = msg.content[0] {
                    result.push(serde_json::json!({
                        "role": role,
                        "content": text,
                    }));
                    continue;
                }
            }

            let content: Vec<serde_json::Value> = msg
                .content
                .iter()
                .filter_map(|block| match block {
                    ContentBlock::Text { text } => Some(serde_json::json!({
                        "type": "text",
                        "text": text,
                    })),
                    ContentBlock::ToolResult { content, .. } => Some(serde_json::json!({
                        "type": "text",
                        "text": content,
                    })),
                    // Tool use and thinking don't map cleanly to OpenAI format
                    // in user/assistant content; skip for now.
                    _ => None,
                })
                .collect();

            result.push(serde_json::json!({
                "role": role,
                "content": content,
            }));
        }

        result
    }

    /// Serialize our tool schemas into OpenAI function-calling format.
    #[allow(dead_code)]
    fn serialize_tools(tools: &[ToolSchema]) -> Vec<serde_json::Value> {
        tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters,
                    },
                })
            })
            .collect()
    }

    /// Build the request body for the OpenAI chat completions endpoint.
    #[allow(dead_code)]
    fn build_request_body(&self, req: &ChatRequest) -> serde_json::Value {
        let mut body = serde_json::json!({
            "model": req.model,
            "max_tokens": req.max_tokens,
            "stream": true,
            "messages": Self::serialize_messages(&req.messages, req.system.as_deref()),
        });

        if !req.tools.is_empty() {
            body["tools"] = serde_json::Value::Array(Self::serialize_tools(&req.tools));
        }

        body
    }

    /// Return the models catalog for OpenRouter.
    fn openrouter_models(&self) -> Vec<ModelSpec> {
        vec![
            ModelSpec {
                id: "deepseek/deepseek-chat".to_string(),
                display: "DeepSeek Chat (Free)".to_string(),
                provider: "openrouter".to_string(),
                context: 64_000,
                free: true,
                caps: Capabilities {
                    tools: true,
                    thinking: false,
                    vision: false,
                    max_output: 8_192,
                    cost_in: 0.0,
                    cost_out: 0.0,
                },
            },
            ModelSpec {
                id: "meta-llama/llama-3.1-405b-instruct".to_string(),
                display: "Llama 3.1 405B".to_string(),
                provider: "openrouter".to_string(),
                context: 128_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: false,
                    vision: false,
                    max_output: 16_384,
                    cost_in: 2.70,
                    cost_out: 2.70,
                },
            },
        ]
    }

    /// Return the models catalog for Nebius.
    fn nebius_models(&self) -> Vec<ModelSpec> {
        vec![
            ModelSpec {
                id: "deepseek-ai/DeepSeek-V3".to_string(),
                display: "DeepSeek V3 (Nebius)".to_string(),
                provider: "nebius".to_string(),
                context: 64_000,
                free: true,
                caps: Capabilities {
                    tools: true,
                    thinking: false,
                    vision: false,
                    max_output: 8_192,
                    cost_in: 0.0,
                    cost_out: 0.0,
                },
            },
            ModelSpec {
                id: "meta-llama/Llama-3.1-405B-Instruct".to_string(),
                display: "Llama 3.1 405B (Nebius)".to_string(),
                provider: "nebius".to_string(),
                context: 128_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: false,
                    vision: false,
                    max_output: 16_384,
                    cost_in: 2.00,
                    cost_out: 2.00,
                },
            },
        ]
    }
}

#[async_trait]
impl Provider for OpenAICompatProvider {
    fn id(&self) -> &str {
        &self.provider_id
    }

    fn models(&self) -> Vec<ModelSpec> {
        match self.provider_id.as_str() {
            "openrouter" => self.openrouter_models(),
            "nebius" => self.nebius_models(),
            _ => Vec::new(),
        }
    }

    async fn stream(
        &self,
        _req: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = StreamEvent> + Send>>> {
        todo!("OpenAI compat streaming implementation")
    }

    fn capabilities(&self, model: &str) -> Option<Capabilities> {
        self.models()
            .into_iter()
            .find(|m| m.id == model)
            .map(|m| m.caps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_openrouter_models() {
        let provider = OpenAICompatProvider::new(
            "openrouter".to_string(),
            "https://openrouter.ai/api".to_string(),
            "test-key".to_string(),
        );
        let models = provider.models();
        assert_eq!(models.len(), 2);
        assert!(models[0].free);
        assert!(!models[1].free);
    }

    #[test]
    fn test_nebius_models() {
        let provider = OpenAICompatProvider::new(
            "nebius".to_string(),
            "https://api.studio.nebius.ai".to_string(),
            "test-key".to_string(),
        );
        let models = provider.models();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].provider, "nebius");
    }

    #[test]
    fn test_serialize_messages_simple() {
        let messages = vec![ChatMessage {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "Hello".to_string(),
            }],
        }];

        let json = OpenAICompatProvider::serialize_messages(&messages, Some("You are helpful."));
        assert_eq!(json.len(), 2); // system + user
        assert_eq!(json[0]["role"], "system");
        assert_eq!(json[1]["role"], "user");
        assert_eq!(json[1]["content"], "Hello");
    }

    #[test]
    fn test_serialize_tools() {
        let tools = vec![ToolSchema {
            name: "search".to_string(),
            description: "Search the web".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": { "query": { "type": "string" } },
            }),
        }];

        let json = OpenAICompatProvider::serialize_tools(&tools);
        assert_eq!(json.len(), 1);
        assert_eq!(json[0]["type"], "function");
        assert_eq!(json[0]["function"]["name"], "search");
    }
}
