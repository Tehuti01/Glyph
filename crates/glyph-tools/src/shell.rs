//! Shell tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct ShellRunTool;
#[async_trait]
impl Tool for ShellRunTool {
    fn name(&self) -> &str { "shell_run" }
    fn description(&self) -> &str { "Run a shell command" }
    fn parameters(&self) -> serde_json::Value { 
        json!({ 
            "type": "object", 
            "properties": { 
                "command": { "type": "string" },
                "cwd": { "type": "string" }
            },
            "required": ["command"]
        }) 
    }
    fn risk_tier(&self) -> RiskTier { RiskTier::Ask }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
        Ok(ToolOutput { content: format!("Ran shell: {}", cmd), is_error: false })
    }
}

pub struct PwdGetTool;
#[async_trait]
impl Tool for PwdGetTool {
    fn name(&self) -> &str { "pwd_get" }
    fn description(&self) -> &str { "Get current working directory" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { true }
    async fn execute(&self, _args: serde_json::Value, ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: ctx.working_dir.to_string_lossy().into_owned(), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(ShellRunTool));
    bus.register(Box::new(PwdGetTool));
}
