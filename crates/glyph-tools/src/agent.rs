//! Agent meta tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct ToolSearchTool;
#[async_trait]
impl Tool for ToolSearchTool {
    fn name(&self) -> &str { "tool_search" }
    fn description(&self) -> &str { "Search available tools" }
    fn parameters(&self) -> serde_json::Value { 
        json!({ 
            "type": "object", 
            "properties": { "query": { "type": "string" } },
            "required": ["query"]
        }) 
    }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { true }
    async fn execute(&self, args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
        Ok(ToolOutput { content: format!("Found tools matching {}", q), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(ToolSearchTool));
}
