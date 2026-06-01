// anthropic.rs — Anthropic Messages API streaming adapter
//
// Implements the full Anthropic Messages API with SSE streaming,
// mapping between GLYPH's canonical types and Anthropic's native format.

use std::pin::Pin;

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use futures_util::{Stream, TryStreamExt, stream};
use reqwest::Client;
use tokio::io::AsyncBufReadExt;
use tokio_util::io::StreamReader;
use tracing::{debug, warn};

use crate::Provider;
use crate::types::*;

/// Provider adapter for the Anthropic Messages API.
#[derive(Debug, Clone)]
pub struct AnthropicProvider {
    client: Client,
    api_key: String,
    base_url: String,
}

impl AnthropicProvider {
    /// Create a new Anthropic provider.
    ///
    /// # Arguments
    /// * `api_key` — Anthropic API key (sk-ant-...)
    /// * `base_url` — API base URL, defaults to `https://api.anthropic.com`
    pub fn new(api_key: String, base_url: Option<String>) -> Self {
        Self {
            client: Client::new(),
            api_key,
            base_url: base_url.unwrap_or_else(|| "https://api.anthropic.com".to_string()),
        }
    }

    /// Serialize our generic `ChatMessage` list into Anthropic's native format.
    ///
    /// Anthropic expects:
    /// ```json
    /// [{ "role": "user", "content": [{ "type": "text", "text": "..." }] }]
    /// ```
    fn serialize_messages(messages: &[ChatMessage]) -> serde_json::Value {
        let msgs: Vec<serde_json::Value> = messages
            .iter()
            .filter(|m| m.role != Role::System) // system is sent separately
            .map(|m| {
                let role = match m.role {
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::System => "user", // shouldn't reach here
                };

                let content: Vec<serde_json::Value> = m
                    .content
                    .iter()
                    .map(|block| match block {
                        ContentBlock::Text { text } => serde_json::json!({
                            "type": "text",
                            "text": text,
                        }),
                        ContentBlock::Thinking { thinking } => serde_json::json!({
                            "type": "thinking",
                            "thinking": thinking,
                        }),
                        ContentBlock::ToolUse { id, name, input } => serde_json::json!({
                            "type": "tool_use",
                            "id": id,
                            "name": name,
                            "input": input,
                        }),
                        ContentBlock::ToolResult {
                            tool_use_id,
                            content,
                            is_error,
                        } => serde_json::json!({
                            "type": "tool_result",
                            "tool_use_id": tool_use_id,
                            "content": content,
                            "is_error": is_error,
                        }),
                    })
                    .collect();

                serde_json::json!({
                    "role": role,
                    "content": content,
                })
            })
            .collect();

        serde_json::Value::Array(msgs)
    }

    /// Serialize our generic `ToolSchema` list into Anthropic's tool format.
    ///
    /// Anthropic expects:
    /// ```json
    /// [{ "name": "...", "description": "...", "input_schema": { ... } }]
    /// ```
    fn serialize_tools(tools: &[ToolSchema]) -> serde_json::Value {
        let tool_defs: Vec<serde_json::Value> = tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "name": t.name,
                    "description": t.description,
                    "input_schema": t.parameters,
                })
            })
            .collect();

        serde_json::Value::Array(tool_defs)
    }

    /// Build the full request body for the Anthropic Messages API.
    fn build_request_body(&self, req: &ChatRequest) -> serde_json::Value {
        let mut body = serde_json::json!({
            "model": req.model,
            "max_tokens": req.max_tokens,
            "stream": true,
            "messages": Self::serialize_messages(&req.messages),
        });

        // System prompt goes at the top level, not in messages.
        if let Some(ref system) = req.system {
            body["system"] = serde_json::json!(system);
        }

        // Tools
        if !req.tools.is_empty() {
            body["tools"] = Self::serialize_tools(&req.tools);
        }

        // Thinking configuration
        match req.thinking {
            ThinkingConfig::Off => {}
            ThinkingConfig::Normal => {
                body["thinking"] = serde_json::json!({
                    "type": "enabled",
                    "budget_tokens": 10_000,
                });
            }
            ThinkingConfig::Deep => {
                body["thinking"] = serde_json::json!({
                    "type": "enabled",
                    "budget_tokens": 50_000,
                });
            }
        }

        body
    }

    /// Parse a single SSE event (event type + data JSON) into a `StreamEvent`.
    fn parse_sse_event(event_type: &str, data: &str) -> Option<StreamEvent> {
        let json: serde_json::Value = match serde_json::from_str(data) {
            Ok(v) => v,
            Err(e) => {
                warn!("Failed to parse SSE data: {e}");
                return Some(StreamEvent::Error(format!("JSON parse error: {e}")));
            }
        };

        match event_type {
            "message_start" => {
                let model = json["message"]["model"]
                    .as_str()
                    .unwrap_or("unknown")
                    .to_string();
                Some(StreamEvent::MessageStart { model })
            }
            "content_block_start" => {
                let block_type = json["content_block"]["type"].as_str().unwrap_or("");
                match block_type {
                    "tool_use" => {
                        let id = json["content_block"]["id"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        let name = json["content_block"]["name"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        Some(StreamEvent::ToolUseStart { id, name })
                    }
                    // For "text" and "thinking" blocks, we wait for the deltas.
                    _ => None,
                }
            }
            "content_block_delta" => {
                let delta_type = json["delta"]["type"].as_str().unwrap_or("");
                match delta_type {
                    "text_delta" => {
                        let text = json["delta"]["text"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        Some(StreamEvent::TextDelta(text))
                    }
                    "thinking_delta" => {
                        let thinking = json["delta"]["thinking"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        Some(StreamEvent::ThinkingDelta(thinking))
                    }
                    "input_json_delta" => {
                        let partial = json["delta"]["partial_json"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        Some(StreamEvent::ToolInputDelta(partial))
                    }
                    _ => {
                        debug!("Unknown content_block_delta type: {delta_type}");
                        None
                    }
                }
            }
            "content_block_stop" => Some(StreamEvent::ToolUseEnd),
            "message_delta" => {
                let stop_reason = json["delta"]["stop_reason"]
                    .as_str()
                    .map(|s| s.to_string());
                let usage = json["usage"].as_object().map(|u| Usage {
                    input_tokens: u
                        .get("input_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize,
                    output_tokens: u
                        .get("output_tokens")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize,
                });
                Some(StreamEvent::MessageDelta { stop_reason, usage })
            }
            "message_stop" => Some(StreamEvent::MessageEnd),
            "error" => {
                let msg = json["error"]["message"]
                    .as_str()
                    .unwrap_or("Unknown error")
                    .to_string();
                Some(StreamEvent::Error(msg))
            }
            "ping" => None,
            _ => {
                debug!("Unknown SSE event type: {event_type}");
                None
            }
        }
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn id(&self) -> &str {
        "anthropic"
    }

    fn models(&self) -> Vec<ModelSpec> {
        vec![
            ModelSpec {
                id: "claude-opus-4-20250514".to_string(),
                display: "Claude Opus 4".to_string(),
                provider: "anthropic".to_string(),
                context: 200_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: true,
                    vision: true,
                    max_output: 32_000,
                    cost_in: 15.0,
                    cost_out: 75.0,
                },
            },
            ModelSpec {
                id: "claude-sonnet-4-20250514".to_string(),
                display: "Claude Sonnet 4".to_string(),
                provider: "anthropic".to_string(),
                context: 200_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: true,
                    vision: true,
                    max_output: 16_000,
                    cost_in: 3.0,
                    cost_out: 15.0,
                },
            },
            ModelSpec {
                id: "claude-haiku-3-5-20241022".to_string(),
                display: "Claude 3.5 Haiku".to_string(),
                provider: "anthropic".to_string(),
                context: 200_000,
                free: false,
                caps: Capabilities {
                    tools: true,
                    thinking: false,
                    vision: true,
                    max_output: 8_192,
                    cost_in: 0.80,
                    cost_out: 4.0,
                },
            },
        ]
    }

    async fn stream(
        &self,
        req: ChatRequest,
    ) -> Result<Pin<Box<dyn Stream<Item = StreamEvent> + Send>>> {
        let url = format!("{}/v1/messages", self.base_url);
        let body = self.build_request_body(&req);

        debug!("Anthropic request to {url}");

        let response = self
            .client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .header("accept", "text/event-stream")
            .json(&body)
            .send()
            .await?;

        if !response.status().is_success() {
            let status = response.status();
            let error_body = response.text().await.unwrap_or_default();
            return Err(anyhow!(
                "Anthropic API error {status}: {error_body}"
            ));
        }

        // Convert the response body into an AsyncRead via StreamReader,
        // then read line-by-line to parse SSE events.
        let byte_stream = response
            .bytes_stream()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e));
        let reader = StreamReader::new(byte_stream);
        let lines = tokio::io::BufReader::new(reader).lines();

        let event_stream = stream::unfold(
            (lines, String::new()),
            |(mut lines, mut current_event_type)| async move {
                loop {
                    let line = match lines.next_line().await {
                        Ok(Some(line)) => line,
                        Ok(None) => return None, // stream ended
                        Err(e) => {
                            return Some((
                                StreamEvent::Error(format!("Stream read error: {e}")),
                                (lines, current_event_type),
                            ));
                        }
                    };

                    let line = line.trim_end().to_string();

                    // SSE format: "event: <type>" followed by "data: <json>"
                    if let Some(event_type) = line.strip_prefix("event: ") {
                        current_event_type = event_type.to_string();
                        continue;
                    }

                    if let Some(data) = line.strip_prefix("data: ") {
                        if let Some(event) =
                            Self::parse_sse_event(&current_event_type, data)
                        {
                            return Some((event, (lines, String::new())));
                        }
                        // Event was filtered (e.g. ping) — continue reading.
                        current_event_type.clear();
                        continue;
                    }

                    // Empty lines and other content are ignored per SSE spec.
                }
            },
        );

        Ok(Box::pin(event_stream))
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
    fn test_serialize_messages() {
        let messages = vec![ChatMessage {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: "Hello".to_string(),
            }],
        }];

        let json = AnthropicProvider::serialize_messages(&messages);
        assert!(json.is_array());
        assert_eq!(json.as_array().unwrap().len(), 1);
        assert_eq!(json[0]["role"], "user");
    }

    #[test]
    fn test_serialize_tools() {
        let tools = vec![ToolSchema {
            name: "read_file".to_string(),
            description: "Read a file".to_string(),
            parameters: serde_json::json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" }
                }
            }),
        }];

        let json = AnthropicProvider::serialize_tools(&tools);
        assert!(json.is_array());
        assert_eq!(json[0]["name"], "read_file");
        assert_eq!(json[0]["input_schema"]["type"], "object");
    }

    #[test]
    fn test_parse_sse_message_start() {
        let data = r#"{"message":{"id":"msg_123","model":"claude-sonnet-4-20250514","role":"assistant"}}"#;
        let event = AnthropicProvider::parse_sse_event("message_start", data);
        assert!(matches!(event, Some(StreamEvent::MessageStart { model }) if model == "claude-sonnet-4-20250514"));
    }

    #[test]
    fn test_parse_sse_text_delta() {
        let data = r#"{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hello"}}"#;
        let event = AnthropicProvider::parse_sse_event("content_block_delta", data);
        assert!(matches!(event, Some(StreamEvent::TextDelta(t)) if t == "Hello"));
    }
}
