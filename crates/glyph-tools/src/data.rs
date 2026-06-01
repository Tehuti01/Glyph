//! Data format tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct JsonFormatTool;
#[async_trait]
impl Tool for JsonFormatTool {
    fn name(&self) -> &str { "json_format" }
    fn description(&self) -> &str { "Format JSON string" }
    fn parameters(&self) -> serde_json::Value { 
        json!({ 
            "type": "object", 
            "properties": { "json": { "type": "string" } },
            "required": ["json"]
        }) 
    }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { true }
    async fn execute(&self, args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        let j = args.get("json").and_then(|v| v.as_str()).unwrap_or("");
        let parsed: serde_json::Value = serde_json::from_str(j)?;
        let formatted = serde_json::to_string_pretty(&parsed)?;
        Ok(ToolOutput { content: formatted, is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(JsonFormatTool));
}
