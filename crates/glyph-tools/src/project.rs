//! Project tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct DetectLanguageTool;
#[async_trait]
impl Tool for DetectLanguageTool {
    fn name(&self) -> &str { "detect_language" }
    fn description(&self) -> &str { "Detect project language" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { true }
    async fn execute(&self, _args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: "Language: Rust".into(), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(DetectLanguageTool));
}
