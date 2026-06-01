//! Editor tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct UndoEditTool;
#[async_trait]
impl Tool for UndoEditTool {
    fn name(&self) -> &str { "undo_edit" }
    fn description(&self) -> &str { "Undo last edit" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Auto }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, _args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: "Undo not implemented in stub".into(), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(UndoEditTool));
}
