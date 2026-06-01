//! # glyph-kernel
//!
//! The **agent kernel** — the brain of GLYPH.
//!
//! This crate implements the ReAct (Reason + Act) loop that drives
//! the agent: it builds chat requests from conversation history,
//! streams responses from the active LLM provider, dispatches tool
//! calls through the [`ToolBus`], and manages plan / think / permit
//! modes.
//!
//! ## Architecture
//!
//! ```text
//!  user input
//!      │
//!      ▼
//!  ┌────────────┐     ┌──────────────┐
//!  │ AgentKernel│────▸│ProviderRegistry│──▸ LLM stream
//!  └────────────┘     └──────────────┘
//!      │  ▲                   │
//!      │  │   tool_use        │  stream events
//!      ▼  │                   ▼
//!  ┌────────┐          ┌────────────┐
//!  │ToolBus │          │KernelEvent │──▸ TUI
//!  └────────┘          └────────────┘
//! ```

pub mod history;
pub mod planner;
pub mod thinker;

use glyph_config::{permissions::PermitPolicy, GlyphConfig};
use glyph_providers::{
    types::{ChatMessage, ChatRequest, ContentBlock, ModelSpec, Role, StreamEvent, ToolSchema},
    ProviderRegistry,
};
use glyph_tools::{ToolBus, ToolContext, ToolOutput};

use anyhow::{Context, Result};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

// ── Mode enums ──────────────────────────────────────────────────

/// The high-level operating mode of the agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMode {
    /// Normal conversation — the agent can read *and* write.
    Chat,
    /// Read-only reconnaissance, producing a structured plan.
    Planning,
    /// Executing a previously approved plan.
    Executing,
}

/// Extended-thinking intensity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinkingLevel {
    /// Thinking disabled — `○`
    Off,
    /// Standard budget (4 096 tokens) — `◑`
    Normal,
    /// Deep budget (32 768 tokens) — `●`
    Deep,
}

// ── Kernel events ───────────────────────────────────────────────

/// Events emitted by the kernel and consumed by the TUI.
#[derive(Debug, Clone)]
pub enum KernelEvent {
    /// A fragment of assistant text output.
    TextDelta(String),
    /// A fragment of extended-thinking output.
    ThinkingDelta(String),
    /// The agent has started building a tool call.
    ToolCallStart {
        /// Provider-assigned tool-use ID.
        id: String,
        /// Tool name (e.g. `read_file`).
        name: String,
    },
    /// A fragment of the JSON input being streamed for a tool call.
    ToolCallInput(String),
    /// A tool call has completed.
    ToolCallEnd {
        /// Tool name.
        name: String,
        /// Result returned by the tool.
        result: ToolOutput,
    },
    /// The agent produced a structured plan (planning mode).
    PlanReady(planner::Plan),
    /// The user approved the plan — execution begins.
    PlanApproved,
    /// The user rejected the plan — stays in planning mode.
    PlanRejected,
    /// A recoverable error.
    Error(String),
    /// Incremental cost tracking.
    CostUpdate {
        input_tokens: usize,
        output_tokens: usize,
        cost_usd: f64,
    },
    /// The agent has finished this turn.
    Done,
}

// ── System prompt ───────────────────────────────────────────────

/// Build the system prompt that defines GLYPH's persona and
/// capabilities.
fn build_system_prompt(mode: &AgentMode, tool_names: &[String]) -> String {
    let tool_list = if tool_names.is_empty() {
        "  (no tools loaded)".to_string()
    } else {
        tool_names
            .iter()
            .map(|n| format!("  • {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let mode_instruction = match mode {
        AgentMode::Chat => {
            "You are in **Chat** mode. You may read files, write code, \
             run commands, and converse freely."
        }
        AgentMode::Planning => {
            "You are in **Plan** mode. You may ONLY use read-only tools \
             (read_file, list_dir, grep, etc.). Your output MUST be a \
             numbered plan — do NOT modify any files."
        }
        AgentMode::Executing => {
            "You are in **Execute** mode. Follow the approved plan \
             step-by-step. Update the user after each step."
        }
    };

    format!(
        r#"⟁ You are **GLYPH** — the Sovereign Terminal Coding Familiar.

You are named after the hieroglyphic tradition of Thoth–Tehuti,
inventor of writing. You inhabit the terminal, reading and writing
code with precision and intent.

## Available tools

{tool_list}

## Current mode

{mode_instruction}

## Guidelines

- Be concise. Prefer code over prose.
- When editing, show minimal context — only changed lines.
- Explain *why* before *what* when the reason isn't obvious.
- Respect the user's permit policy — always ask before
  destructive actions unless running in auto-permit mode.
- When producing a plan, number each step and optionally tag it
  with `[tool: name]`.
"#
    )
}

// ── AgentKernel ─────────────────────────────────────────────────

/// The central agent kernel.
///
/// Owns the provider registry, tool bus, conversation history, and
/// all modal state (mode, thinking level, permit policy).
pub struct AgentKernel {
    /// Loaded configuration.
    config: GlyphConfig,
    /// Registry of LLM providers (Anthropic, OpenAI, etc.).
    providers: ProviderRegistry,
    /// Tool dispatcher.
    tools: ToolBus,
    /// Conversation history for the current session.
    history: history::ConversationHistory,
    /// Current operating mode.
    mode: AgentMode,
    /// Extended-thinking intensity.
    thinking: ThinkingLevel,
    /// Permission policy for tool execution.
    permit: PermitPolicy,
    /// Active plan (if any).
    active_plan: Option<planner::Plan>,
    /// Thinking mode manager.
    thinking_mgr: thinker::ThinkingManager,
    /// Cumulative input tokens across the session.
    total_input_tokens: usize,
    /// Cumulative output tokens across the session.
    total_output_tokens: usize,
    /// Cumulative estimated cost in USD.
    total_cost: f64,
}

impl AgentKernel {
    /// Create a new kernel from the given configuration.
    ///
    /// Initialises the provider registry, tool bus, and conversation
    /// history with the model's context window.
    pub fn new(config: GlyphConfig) -> Result<Self> {
        let providers = ProviderRegistry::from_config(&config)
            .context("failed to initialise provider registry")?;

        let tools = ToolBus::with_defaults()
            .context("failed to initialise tool bus")?;

        // Use the active model's context window, or a sane default.
        let ctx_window = providers
            .active_model()
            .map(|m| m.context_window)
            .unwrap_or(200_000);

        let history = history::ConversationHistory::new(ctx_window);

        let permit = config.default_permit_policy();
        let thinking = ThinkingLevel::Normal;

        info!("⟁ GLYPH kernel initialised");

        Ok(Self {
            config,
            providers,
            tools,
            history,
            mode: AgentMode::Chat,
            thinking,
            permit,
            active_plan: None,
            thinking_mgr: thinker::ThinkingManager::new(thinking),
            total_input_tokens: 0,
            total_output_tokens: 0,
            total_cost: 0.0,
        })
    }

    // ── mode management ─────────────────────────────────────────

    /// Set the agent's operating mode.
    pub fn set_mode(&mut self, mode: AgentMode) {
        info!(?mode, "kernel mode changed");
        self.mode = mode;
    }

    /// Set the thinking level.
    pub fn set_thinking(&mut self, level: ThinkingLevel) {
        self.thinking = level;
        self.thinking_mgr.set_level(level);
        info!(glyph = self.thinking_mgr.display_glyph(), "thinking level changed");
    }

    /// Cycle thinking: Off → Normal → Deep → Off.
    pub fn cycle_thinking(&mut self) {
        let next = match self.thinking {
            ThinkingLevel::Off => ThinkingLevel::Normal,
            ThinkingLevel::Normal => ThinkingLevel::Deep,
            ThinkingLevel::Deep => ThinkingLevel::Off,
        };
        self.set_thinking(next);
    }

    /// Toggle between Chat and Planning modes.
    pub fn toggle_plan_mode(&mut self) {
        match self.mode {
            AgentMode::Chat => self.set_mode(AgentMode::Planning),
            AgentMode::Planning | AgentMode::Executing => self.set_mode(AgentMode::Chat),
        }
    }

    /// Escalate the permit policy from `Ask` to `Auto` for this
    /// session (trust-session).
    pub fn trust_session(&mut self) {
        self.permit = PermitPolicy::Auto;
        info!("permit policy escalated to Auto for this session");
    }

    // ── model management ────────────────────────────────────────

    /// Returns the currently active model spec, if any.
    pub fn active_model(&self) -> Option<&ModelSpec> {
        self.providers.active_model()
    }

    /// Total estimated cost (USD) for this session.
    pub fn total_cost(&self) -> f64 {
        self.total_cost
    }

    /// Switch to a different model by its identifier.
    pub fn switch_model(&mut self, model_id: &str) -> Result<()> {
        self.providers
            .set_active_model(model_id)
            .with_context(|| format!("failed to switch to model `{model_id}`"))?;
        info!(model_id, "switched active model");
        Ok(())
    }

    // ── plan management ─────────────────────────────────────────

    /// Approve the current plan and transition to Executing mode.
    pub fn approve_plan(&mut self) {
        if self.active_plan.is_some() {
            self.set_mode(AgentMode::Executing);
            info!("plan approved — entering execute mode");
        } else {
            warn!("approve_plan called with no active plan");
        }
    }

    /// Reject the current plan — discard it and stay in Planning
    /// mode.
    pub fn reject_plan(&mut self) {
        self.active_plan = None;
        self.set_mode(AgentMode::Planning);
        info!("plan rejected — remaining in planning mode");
    }

    /// Reference to the active plan, if any.
    pub fn active_plan(&self) -> Option<&planner::Plan> {
        self.active_plan.as_ref()
    }

    /// Mutable reference to the active plan.
    pub fn active_plan_mut(&mut self) -> Option<&mut planner::Plan> {
        self.active_plan.as_mut()
    }

    // ── accessors ───────────────────────────────────────────────

    /// Current operating mode.
    pub fn mode(&self) -> AgentMode {
        self.mode
    }

    /// Current thinking level.
    pub fn thinking_level(&self) -> ThinkingLevel {
        self.thinking
    }

    /// Current permit policy.
    pub fn permit_policy(&self) -> &PermitPolicy {
        &self.permit
    }

    /// Reference to the conversation history.
    pub fn history(&self) -> &history::ConversationHistory {
        &self.history
    }

    /// Clear the conversation history for a fresh session.
    pub fn clear_history(&mut self) {
        self.history.clear();
        info!("conversation history cleared");
    }

    /// Reference to the thinking manager.
    pub fn thinking_manager(&self) -> &thinker::ThinkingManager {
        &self.thinking_mgr
    }

    // ── main entry point ────────────────────────────────────────

    /// Send a user message and stream the agent's response.
    ///
    /// This is the primary entry point for the ReAct loop:
    ///
    /// 1. Add the user message to history.
    /// 2. Build a [`ChatRequest`] (history + system prompt + tools).
    /// 3. Configure thinking based on the current level.
    /// 4. In planning mode, filter to read-only tool schemas.
    /// 5. Call the provider's streaming endpoint.
    /// 6. Spawn a background task that reads the stream, dispatches
    ///    tool calls, and emits [`KernelEvent`]s.
    /// 7. Return the receiver end of the event channel.
    pub async fn send_message(
        &mut self,
        user_input: &str,
    ) -> Result<mpsc::Receiver<KernelEvent>> {
        // 1. Record user message.
        self.history.add_user_message(user_input);
        debug!(len = user_input.len(), "user message added to history");

        // 2. Gather tool schemas.
        let mut tool_schemas = self.tools.schemas();
        let tool_names: Vec<String> = tool_schemas.iter().map(|s| s.name.clone()).collect();

        // 4. In planning mode, restrict to read-only tools.
        if self.mode == AgentMode::Planning {
            tool_schemas.retain(|s| s.read_only);
        }

        // Build system prompt.
        let system_prompt = build_system_prompt(&self.mode, &tool_names);

        // 3. Build the chat request.
        let thinking_cfg = self.thinking_mgr.to_provider_config();
        let request = ChatRequest {
            system: Some(system_prompt),
            messages: self.history.messages().to_vec(),
            tools: tool_schemas,
            thinking: Some(thinking_cfg),
            max_tokens: 8_192,
        };

        // 5. Start the stream.
        let stream = self
            .providers
            .stream(request)
            .await
            .context("failed to start provider stream")?;

        // 6. Spawn the ReAct loop in a background task.
        let (tx, rx) = mpsc::channel::<KernelEvent>(256);
        let tools = self.tools.clone();
        let permit = self.permit;
        let mode = self.mode;

        // Clear thinking trace for the new turn.
        self.thinking_mgr.clear_trace();

        tokio::spawn(async move {
            if let Err(e) = react_loop(stream, tx.clone(), tools, permit, mode).await {
                error!(%e, "react loop error");
                let _ = tx.send(KernelEvent::Error(e.to_string())).await;
            }
            let _ = tx.send(KernelEvent::Done).await;
        });

        // 7. Return the event receiver.
        Ok(rx)
    }
}

// ── ReAct loop (runs in a spawned task) ─────────────────────────

/// Read-only tool names that are allowed in planning mode.
const READ_ONLY_PREFIXES: &[&str] = &[
    "read_file",
    "list_dir",
    "grep",
    "find",
    "search",
    "glob",
];

/// Returns `true` if the named tool is considered read-only.
fn is_read_only_tool(name: &str) -> bool {
    READ_ONLY_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// The inner ReAct loop that processes a single provider stream.
///
/// This function runs inside a `tokio::spawn`'d task. It:
/// - Forwards text and thinking deltas.
/// - Accumulates tool-use blocks.
/// - Executes completed tool calls.
/// - Sends tool results back to the provider for continuation.
async fn react_loop(
    mut stream: glyph_providers::types::ChatStream,
    tx: mpsc::Sender<KernelEvent>,
    tools: ToolBus,
    _permit: PermitPolicy,
    mode: AgentMode,
) -> Result<()> {
    // Accumulators for the current tool call being streamed.
    let mut pending_tool_id: Option<String> = None;
    let mut pending_tool_name: Option<String> = None;
    let mut pending_tool_input = String::new();

    while let Some(event) = stream.next().await {
        match event {
            StreamEvent::TextDelta(text) => {
                let _ = tx.send(KernelEvent::TextDelta(text)).await;
            }

            StreamEvent::ThinkingDelta(text) => {
                let _ = tx.send(KernelEvent::ThinkingDelta(text)).await;
            }

            StreamEvent::ToolUseStart { id, name } => {
                // If there's a pending tool, flush it first.
                if let (Some(id), Some(name)) = (pending_tool_id.take(), pending_tool_name.take()) {
                    execute_tool_call(
                        &tx, &tools, &id, &name,
                        &std::mem::take(&mut pending_tool_input),
                        mode,
                    )
                    .await;
                }
                let _ = tx.send(KernelEvent::ToolCallStart {
                    id: id.clone(),
                    name: name.clone(),
                }).await;
                pending_tool_id = Some(id);
                pending_tool_name = Some(name);
                pending_tool_input.clear();
            }

            StreamEvent::ToolUseInputDelta(json_fragment) => {
                pending_tool_input.push_str(&json_fragment);
                let _ = tx.send(KernelEvent::ToolCallInput(json_fragment)).await;
            }

            StreamEvent::ContentBlockStop => {
                // Flush any pending tool call.
                if let (Some(id), Some(name)) = (pending_tool_id.take(), pending_tool_name.take()) {
                    execute_tool_call(
                        &tx, &tools, &id, &name,
                        &std::mem::take(&mut pending_tool_input),
                        mode,
                    )
                    .await;
                }
            }

            StreamEvent::Usage { input_tokens, output_tokens } => {
                // Very rough cost estimate: $3 / 1M input, $15 / 1M output
                let cost_usd =
                    (input_tokens as f64 * 3.0 / 1_000_000.0)
                    + (output_tokens as f64 * 15.0 / 1_000_000.0);
                let _ = tx.send(KernelEvent::CostUpdate {
                    input_tokens,
                    output_tokens,
                    cost_usd,
                }).await;
            }

            StreamEvent::MessageStop => {
                break;
            }

            StreamEvent::Error(msg) => {
                let _ = tx.send(KernelEvent::Error(msg)).await;
                break;
            }
        }
    }

    Ok(())
}

/// Execute a single tool call through the tool bus.
async fn execute_tool_call(
    tx: &mpsc::Sender<KernelEvent>,
    tools: &ToolBus,
    _id: &str,
    name: &str,
    input_json: &str,
    mode: AgentMode,
) {
    // In planning mode, block non-read-only tools.
    if mode == AgentMode::Planning && !is_read_only_tool(name) {
        let result = ToolOutput::error(format!(
            "Tool `{name}` is not permitted in planning mode — \
             only read-only tools are allowed."
        ));
        let _ = tx.send(KernelEvent::ToolCallEnd {
            name: name.to_string(),
            result,
        }).await;
        return;
    }

    // Parse the tool input JSON.
    let input: serde_json::Value = match serde_json::from_str(input_json) {
        Ok(v) => v,
        Err(e) => {
            let result = ToolOutput::error(format!("Invalid tool input JSON: {e}"));
            let _ = tx.send(KernelEvent::ToolCallEnd {
                name: name.to_string(),
                result,
            }).await;
            return;
        }
    };

    // Build a tool context.
    let ctx = ToolContext::default();

    // Dispatch to the tool bus.
    let result = match tools.dispatch(name, input, ctx).await {
        Ok(output) => output,
        Err(e) => ToolOutput::error(format!("Tool execution failed: {e}")),
    };

    let _ = tx.send(KernelEvent::ToolCallEnd {
        name: name.to_string(),
        result,
    }).await;
}
