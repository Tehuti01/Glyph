//! LSP client for GLYPH — stub for v0.1
//! Full implementation coming in v0.2 with tower-lsp.

use anyhow::Result;

/// Stub LSP client interface
pub struct LspClient {
    _initialized: bool,
}

impl LspClient {
    pub fn new() -> Self {
        Self { _initialized: false }
    }

    pub async fn diagnostics(&self, _path: &str) -> Result<Vec<String>> {
        Ok(vec!["LSP not yet connected — v0.2 feature".to_string()])
    }

    pub async fn document_symbols(&self, _path: &str) -> Result<Vec<String>> {
        Ok(vec![])
    }

    pub async fn hover(&self, _path: &str, _line: usize, _col: usize) -> Result<Option<String>> {
        Ok(None)
    }
}

impl Default for LspClient {
    fn default() -> Self {
        Self::new()
    }
}
