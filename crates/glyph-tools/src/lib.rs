//! Tool bus and registry for GLYPH.
//!
//! Every capability the agent can invoke is modelled as a [`Tool`] and
//! registered with the central [`ToolBus`].  The bus supports discovery,
//! fuzzy search, schema export, and read-only filtering (for plan mode).

pub mod agent;
pub mod build;
pub mod data;
pub mod editor;
pub mod fs;
pub mod git;
pub mod pkg;
pub mod project;
pub mod search;
pub mod shell;
pub mod web;

use async_trait::async_trait;
use glyph_config::permissions::RiskTier;

// ── Tool trait ──────────────────────────────────────────────────────────

/// A single agent-callable tool.
///
/// Implementors expose metadata (name, description, JSON-schema parameters,
/// risk tier) and an async `execute` method that carries out the work.
#[async_trait]
pub trait Tool: Send + Sync {
    /// Machine-readable name, e.g. `"read_file"`.
    fn name(&self) -> &str;

    /// Human-readable one-liner.
    fn description(&self) -> &str;

    /// JSON Schema describing the parameters object.
    fn parameters(&self) -> serde_json::Value;

    /// Risk tier governing auto-approval.
    fn risk_tier(&self) -> RiskTier;

    /// Whether this tool only reads state (safe for plan mode).
    fn is_read_only(&self) -> bool;

    /// Execute the tool with the given arguments and context.
    async fn execute(
        &self,
        args: serde_json::Value,
        ctx: &ToolContext,
    ) -> anyhow::Result<ToolOutput>;
}

// ── Supporting types ────────────────────────────────────────────────────

/// Ambient context threaded through every tool invocation.
pub struct ToolContext {
    /// Root working directory for relative path resolution.
    pub working_dir: std::path::PathBuf,
    /// Unique session identifier.
    pub session_id: String,
}

/// Value returned by a tool after execution.
pub struct ToolOutput {
    /// The textual content (may be JSON, plain text, etc.).
    pub content: String,
    /// Whether the invocation should be treated as an error.
    pub is_error: bool,
}

impl ToolOutput {
    /// Convenience constructor for a successful result.
    pub fn ok(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            is_error: false,
        }
    }

    /// Convenience constructor for an error result.
    pub fn err(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            is_error: true,
        }
    }
}

// ── Tool Bus ────────────────────────────────────────────────────────────

/// Central registry of all available tools.
pub struct ToolBus {
    tools: Vec<Box<dyn Tool>>,
}

impl ToolBus {
    /// Create an empty bus.
    pub fn new() -> Self {
        Self { tools: Vec::new() }
    }

    /// Register a single tool.
    pub fn register(&mut self, tool: Box<dyn Tool>) {
        self.tools.push(tool);
    }

    /// Register every built-in tool from all submodules.
    pub fn register_defaults(&mut self) {
        fs::register_all(self);
        search::register_all(self);
        git::register_all(self);
        build::register_all(self);
        pkg::register_all(self);
        data::register_all(self);
        web::register_all(self);
        agent::register_all(self);
        project::register_all(self);
        shell::register_all(self);
        editor::register_all(self);
    }

    /// Look up a tool by exact name.
    pub fn find(&self, name: &str) -> Option<&dyn Tool> {
        self.tools
            .iter()
            .find(|t| t.name() == name)
            .map(|t| t.as_ref())
    }

    /// Fuzzy-search tools whose name or description contains `query`
    /// (case-insensitive).
    pub fn search(&self, query: &str) -> Vec<&dyn Tool> {
        let q = query.to_lowercase();
        self.tools
            .iter()
            .filter(|t| {
                t.name().to_lowercase().contains(&q)
                    || t.description().to_lowercase().contains(&q)
            })
            .map(|t| t.as_ref())
            .collect()
    }

    /// Return a slice over every registered tool.
    pub fn all(&self) -> &[Box<dyn Tool>] {
        &self.tools
    }

    /// Return only read-only tools (suitable for plan mode).
    pub fn read_only_tools(&self) -> Vec<&dyn Tool> {
        self.tools
            .iter()
            .filter(|t| t.is_read_only())
            .map(|t| t.as_ref())
            .collect()
    }

    /// Export JSON Schema descriptors for every registered tool.
    pub fn tool_schemas(&self) -> Vec<serde_json::Value> {
        self.tools
            .iter()
            .map(|t| {
                serde_json::json!({
                    "name": t.name(),
                    "description": t.description(),
                    "parameters": t.parameters(),
                    "risk_tier": format!("{:?}", t.risk_tier()),
                    "read_only": t.is_read_only(),
                })
            })
            .collect()
    }
}

impl Default for ToolBus {
    fn default() -> Self {
        Self::new()
    }
}
