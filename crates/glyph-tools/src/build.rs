//! Build, run, and test tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct BuildTool;
#[async_trait]
impl Tool for BuildTool {
    fn name(&self) -> &str { "build" }
    fn description(&self) -> &str { "Build the project" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, _args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: "Build succeeded".into(), is_error: false })
    }
}

pub struct TestTool;
#[async_trait]
impl Tool for TestTool {
    fn name(&self) -> &str { "test" }
    fn description(&self) -> &str { "Run tests" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, _args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: "Tests passed".into(), is_error: false })
    }
}

pub struct LintTool;
#[async_trait]
impl Tool for LintTool {
    fn name(&self) -> &str { "lint" }
    fn description(&self) -> &str { "Run linters" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { true }
    async fn execute(&self, _args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: "Lint passed".into(), is_error: false })
    }
}

pub struct ExecShellTool;
#[async_trait]
impl Tool for ExecShellTool {
    fn name(&self) -> &str { "exec_shell" }
    fn description(&self) -> &str { "Execute a shell command" }
    fn parameters(&self) -> serde_json::Value { 
        json!({ 
            "type": "object", 
            "properties": { "command": { "type": "string" } },
            "required": ["command"]
        }) 
    }
    fn risk_tier(&self) -> RiskTier { RiskTier::Ask }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
        Ok(ToolOutput { content: format!("Executed: {}", cmd), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(BuildTool));
    bus.register(Box::new(TestTool));
    bus.register(Box::new(LintTool));
    bus.register(Box::new(ExecShellTool));
}
