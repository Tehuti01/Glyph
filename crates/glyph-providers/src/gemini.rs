// gemini.rs — Google Gemini generateContent streaming adapter
//
// Maps between GLYPH's canonical types and Gemini's REST API format.
// This is a v0.1 stub: the struct and trait impl compile, but the
// streaming body is left as todo!() for now.

use std::pin::Pin;

use anyhow::Result;
use async_trait::async_trait;
use futures_util::Stream;
use reqwest::Client;

use crate::Provider;
use crate::types::*;

/// Provider adapter for the Google Gemini API.
#[derive(Debug, Clone)]
pub struct GeminiProvider {
    client: Client,
    api_key: String,
}

impl GeminiProvider {
    /// Create a new Gemini provider.
    ///
    /// # Arguments
    /// * `api_key` — Google AI API key
    pub fn new(api_key: String) -> Self {
        Self {
            client: Client::new(),
            api_key,
        }
    }

    /// Serialize our generic messages into Gemini's `contents` format.
    ///
    /// Gemini expects:
    /// ```json
    /// { "contents": [{ "role": "user", "parts": [{ "text": "..." }] }] }
    /// ```
    #[allow(dead_code)]
    fn serialize_contents(messages: &[ChatMessage]) -> serde_json::Value {
        let contents: Vec<serde_json::Value> = messages
            .iter()
            .filter(|m| m.role != Role::System) // system goes to systemInstruction
            .map(|m| {
                let role = match m.role {
                    Role::User => "user",
                    Role::Assistant => "model",
                    Role::System => "user", // filtered above
                };

                let parts: Vec<serde_json::Value> = m
                    .content
                    .iter()
                    .map(|block| match block {
                        ContentBlock::Text { text } => serde_json::json!({ "text": text }),
                        ContentBlock::Thinking { thinking } => {
                            serde_json::json!({ "text": thinking })
                        }
                        ContentBlock::ToolUse { name, input, .. } => serde_json::json!({
                            "functionCall": {
                                "name": name,
                                "args": input,
                            }
                        }),
                        ContentBlock::ToolResult {
                            tool_use_id,
                            content,
                            ..
                        } => serde_json::json!({
                            "functionResponse": {
                                "name": tool_use_id,
                                "response": { "result": content },
                            }
                        }),
                    })
                    .collect();

                serde_json::json!({
                    "role": role,
                    "parts": parts,
                })
            })
            .collect();

        serde_json::Value::Array(contents)
    }

    /// Serialize our tool schemas into Gemini's `functionDeclarations` format.
    #[allow(dead_code)]
    fn serialize_tools(tools: &[ToolSchema]) -> serde_json::Value {
        let declarations: Vec<serde_json::Value> = tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters,
                })
            })
            .collect();

        serde_json::json!([{
            "functionDeclarations": declarations,
        }])
    }

    /// Build the full request body for the Gemini generateContent API.
    #[allow(dead_code)]
    fn build_request_body(&self, req: &ChatRequest) -> serde_json::Value {
        let mut body = serde_json::json!({
            "contents": Self::serialize_contents(&req.messages),
        });

        // System instruction
        if let Some(ref system) = req.system {
            body["systemInstruction"] = serde_json::json!({
                "parts": [{ "text": system }],
            });
        }

        // Tools
        if !req.tools.is_empty() {
            body["tools"] = Self::serialize_tools(&req.tools);
        }

        // Generation config
        body["generationConfig"] = serde_json::json!({
            "maxOutputTokens": req.max_tokens,
        });

        body
    }

    /// Construct the streaming endpoint URL for a given model.
    #[allow(dead_code)]
    fn streaming_url(&self, model: &str) -> String {
        format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse&key={}",
            self.api_key
        )
    }
}

#[async_trait]
impl Provider for GeminiProvider {
    fn id(&self) -> &str {
        "gemini"
    }

    fn models(&self) -> Vec<ModelSpec> {
        vec![
            ModelSpec {
                id: "gemini-2.5-pro".to_string(),
                display: "Gemini 2.5 Pro".to_string(),
                provider: "gemini".to_string(),
                context: 1_000_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: true,
                    vision: true,
                    max_output: 65_536,
                    cost_in: 1.25,
                    cost_out: 10.0,
                },
            },
            ModelSpec {
                id: "gemini-2.5-flash".to_string(),
                display: "Gemini 2.5 Flash".to_string(),
                provider: "gemini".to_string(),
                context: 1_000_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: true,
                    vision: true,
                    max_output: 65_536,
                    cost_in: 0.15,
                    cost_out: 0.60,
                },
            },
        ]
    }

    async fn stream(
        &self,
        _req: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = StreamEvent> + Send>>> {
        todo!("Gemini streaming implementation")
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
    fn test_gemini_models() {
        let provider = GeminiProvider::new("test-key".to_string());
        let models = provider.models();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "gemini-2.5-pro");
        assert_eq!(models[1].id, "gemini-2.5-flash");
    }

    #[test]
    fn test_gemini_capabilities() {
        let provider = GeminiProvider::new("test-key".to_string());
        let caps = provider.capabilities("gemini-2.5-pro");
        assert!(caps.is_some());
        let caps = caps.unwrap();
        assert!(caps.tools);
        assert!(caps.thinking);
        assert_eq!(caps.max_output, 65_536);
    }

    #[test]
    fn test_serialize_contents() {
        let messages = vec![ChatMessage {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "Hello Gemini".to_string(),
            }],
        }];

        let json = GeminiProvider::serialize_contents(&messages);
        assert!(json.is_array());
        assert_eq!(json[0]["role"], "user");
        assert_eq!(json[0]["parts"][0]["text"], "Hello Gemini");
    }
}
