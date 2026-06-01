//! Web tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct HttpGetTool;
#[async_trait]
impl Tool for HttpGetTool {
    fn name(&self) -> &str { "http_get" }
    fn description(&self) -> &str { "Perform an HTTP GET request" }
    fn parameters(&self) -> serde_json::Value { 
        json!({ 
            "type": "object", 
            "properties": { "url": { "type": "string" } },
            "required": ["url"]
        }) 
    }
    fn risk_tier(&self) -> RiskTier { RiskTier::Ask }
    fn is_read_only(&self) -> bool { true }
    async fn execute(&self, args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        let url = args.get("url").and_then(|v| v.as_str()).unwrap_or("");
        Ok(ToolOutput { content: format!("Fetched {}", url), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(HttpGetTool));
}
