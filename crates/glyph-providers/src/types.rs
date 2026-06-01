// types.rs — Shared message types for multi-provider LLM interface
//
// These types form the canonical internal representation that all providers
// map to/from. This decouples the kernel from any specific LLM API format.

use serde::{Deserialize, Serialize};

/// The role of a participant in a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
    System,
}

/// A single block of content within a message.
///
/// Messages can contain multiple content blocks — e.g. an assistant response
/// that includes both text and a tool invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    /// Plain text content.
    Text { text: String },
    /// Extended thinking / chain-of-thought content.
    Thinking { thinking: String },
    /// A tool invocation request from the assistant.
    ToolUse {
        id: String,
        name: String,
        input: serde_json::Value,
    },
    /// The result of a tool invocation, sent back as user content.
    ToolResult {
        tool_use_id: String,
        content: String,
        is_error: bool,
    },
}

/// A single message in the conversation history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: Role,
    pub content: Vec<ContentBlock>,
}

/// Configuration for extended thinking / chain-of-thought.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThinkingConfig {
    /// Thinking is disabled.
    Off,
    /// Normal thinking budget.
    Normal,
    /// Deep / extended thinking budget.
    Deep,
}

impl Default for ThinkingConfig {
    fn default() -> Self {
        Self::Off
    }
}

/// Schema definition for a tool that the model can invoke.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    /// The tool's unique name (e.g. "read_file").
    pub name: String,
    /// Human-readable description of what the tool does.
    pub description: String,
    /// JSON Schema describing the tool's input parameters.
    pub parameters: serde_json::Value,
}

/// A request to generate a chat completion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    /// The model identifier (e.g. "claude-sonnet-4-20250514").
    pub model: String,
    /// Optional system prompt, sent outside the message array.
    pub system: Option<String>,
    /// The conversation messages.
    pub messages: Vec<ChatMessage>,
    /// Tool definitions available to the model.
    pub tools: Vec<ToolSchema>,
    /// Maximum tokens to generate.
    pub max_tokens: usize,
    /// Thinking / chain-of-thought configuration.
    pub thinking: ThinkingConfig,
    /// Whether to stream the response.
    pub stream: bool,
}

/// A single event in a streaming response.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    /// A chunk of generated text.
    TextDelta(String),
    /// A chunk of thinking / chain-of-thought text.
    ThinkingDelta(String),
    /// The model has started a tool invocation.
    ToolUseStart { id: String, name: String },
    /// A chunk of tool input JSON.
    ToolInputDelta(String),
    /// The model has finished the current tool invocation block.
    ToolUseEnd,
    /// The response message has started (includes model info).
    MessageStart { model: String },
    /// Metadata delta — stop reason and/or usage stats.
    MessageDelta {
        stop_reason: Option<String>,
        usage: Option<Usage>,
    },
    /// The response message has ended.
    MessageEnd,
    /// An error occurred during streaming.
    Error(String),
}

/// Token usage statistics for a response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: usize,
    pub output_tokens: usize,
}

/// Specification for a model exposed by a provider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSpec {
    /// Model identifier (e.g. "claude-sonnet-4-20250514").
    pub id: String,
    /// Human-friendly display name.
    pub display: String,
    /// Provider identifier (e.g. "anthropic").
    pub provider: String,
    /// Context window size in tokens.
    pub context: usize,
    /// Whether this model is free to use.
    pub free: bool,
    /// Capability flags and cost info.
    pub caps: Capabilities,
}

/// Capability flags and pricing for a model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    /// Whether the model supports tool use / function calling.
    pub tools: bool,
    /// Whether the model supports extended thinking.
    pub thinking: bool,
    /// Whether the model supports vision (image inputs).
    pub vision: bool,
    /// Maximum output tokens the model can generate.
    pub max_output: usize,
    /// Cost per million input tokens (USD).
    pub cost_in: f64,
    /// Cost per million output tokens (USD).
    pub cost_out: f64,
}
