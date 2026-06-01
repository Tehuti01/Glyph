//! MCP client for GLYPH — stub for v0.1
//! Full implementation coming in v0.3.

use anyhow::Result;
use serde::{Deserialize, Serialize};

/// An external MCP tool descriptor
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

/// An MCP server connection
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    #[serde(default)]
    pub env: std::collections::HashMap<String, String>,
}

/// Stub MCP client
pub struct McpClient {
    servers: Vec<McpServerConfig>,
}

impl McpClient {
    pub fn new() -> Self {
        Self { servers: vec![] }
    }

    pub async fn connect(&mut self, _config: McpServerConfig) -> Result<()> {
        anyhow::bail!("MCP client not yet implemented — v0.3 feature")
    }

    pub async fn list_tools(&self) -> Result<Vec<McpTool>> {
        Ok(vec![])
    }

    pub async fn call_tool(&self, _name: &str, _args: serde_json::Value) -> Result<String> {
        anyhow::bail!("MCP client not yet implemented — v0.3 feature")
    }

    pub fn connected_servers(&self) -> &[McpServerConfig] {
        &self.servers
    }
}

impl Default for McpClient {
    fn default() -> Self {
        Self::new()
    }
}
