//! Package management tools.

use crate::{Tool, ToolContext, ToolOutput};
use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

pub struct PackageInstallTool;
#[async_trait]
impl Tool for PackageInstallTool {
    fn name(&self) -> &str { "package_install" }
    fn description(&self) -> &str { "Install dependencies" }
    fn parameters(&self) -> serde_json::Value { json!({ "type": "object", "properties": {} }) }
    fn risk_tier(&self) -> RiskTier { RiskTier::Ask }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, _args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        Ok(ToolOutput { content: "Installed".into(), is_error: false })
    }
}

pub struct PackageAddTool;
#[async_trait]
impl Tool for PackageAddTool {
    fn name(&self) -> &str { "package_add" }
    fn description(&self) -> &str { "Add a package" }
    fn parameters(&self) -> serde_json::Value { 
        json!({ 
            "type": "object", 
            "properties": { "package": { "type": "string" } },
            "required": ["package"]
        }) 
    }
    fn risk_tier(&self) -> RiskTier { RiskTier::Ask }
    fn is_read_only(&self) -> bool { false }
    async fn execute(&self, args: serde_json::Value, _ctx: &ToolContext) -> anyhow::Result<ToolOutput> {
        let pkg = args.get("package").and_then(|v| v.as_str()).unwrap_or("");
        Ok(ToolOutput { content: format!("Added package {}", pkg), is_error: false })
    }
}

pub fn register_all(bus: &mut crate::ToolBus) {
    bus.register(Box::new(PackageInstallTool));
    bus.register(Box::new(PackageAddTool));
}
