//! Tool permission system for GLYPH.
//!
//! Every tool invocation is classified into one of three [`RiskTier`]s
//! (`Auto`, `Ask`, `Block`) according to the user's [`PermissionsConfig`].
//! A [`PermitPolicy`] tracks per-session trust escalation.

use serde::{Deserialize, Serialize};

// ── Risk Tier ───────────────────────────────────────────────────────────────

/// The risk classification for a tool invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RiskTier {
    /// The tool runs without confirmation.
    Auto,
    /// The user is prompted before execution.
    Ask,
    /// The tool is unconditionally denied.
    Block,
}

// ── Permissions Config ──────────────────────────────────────────────────────

/// Configurable permission lists loaded from `config.toml`.
///
/// Each list contains tool name patterns (supporting trailing `*` globs,
/// e.g. `lsp_*` matches `lsp_hover`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PermissionsConfig {
    /// Tools that execute without user confirmation.
    #[serde(default)]
    pub auto: Vec<String>,

    /// Tools that require explicit approval each time.
    #[serde(default)]
    pub ask: Vec<String>,

    /// Tools that are unconditionally denied.
    #[serde(default)]
    pub block: Vec<String>,
}

impl Default for PermissionsConfig {
    fn default() -> Self {
        Self {
            auto: vec![
                "read_file".into(),
                "search_code".into(),
                "git_status".into(),
                "lsp_*".into(),
                "build".into(),
                "test".into(),
            ],
            ask: vec![
                "write_file".into(),
                "edit_file".into(),
                "git_commit".into(),
                "package_install".into(),
            ],
            block: vec![
                "git_push_force".into(),
                "delete_recursive".into(),
                "shell_sudo".into(),
                "secret_write".into(),
            ],
        }
    }
}

// ── Pattern Matching ────────────────────────────────────────────────────────

/// Returns `true` if `tool_name` matches `pattern`.
///
/// Supports a single trailing `*` glob:
/// - `"lsp_*"` matches `"lsp_hover"`, `"lsp_completion"`, etc.
/// - `"read_file"` matches only `"read_file"`.
fn pattern_matches(pattern: &str, tool_name: &str) -> bool {
    if let Some(prefix) = pattern.strip_suffix('*') {
        tool_name.starts_with(prefix)
    } else {
        pattern == tool_name
    }
}

/// Returns `true` if `tool_name` matches any pattern in `patterns`.
fn matches_any(patterns: &[String], tool_name: &str) -> bool {
    patterns.iter().any(|p| pattern_matches(p, tool_name))
}

// ── Permit Policy ───────────────────────────────────────────────────────────

/// Session-scoped permission policy.
///
/// Wraps a [`PermissionsConfig`] and adds the ability to escalate
/// `Ask`-tier tools to `Auto` for the remainder of the session.
#[derive(Debug, Clone)]
pub struct PermitPolicy {
    /// When `true`, all `Ask`-tier tools are treated as `Auto`.
    pub trusted: bool,
}

impl Default for PermitPolicy {
    fn default() -> Self {
        Self { trusted: false }
    }
}

impl PermitPolicy {
    /// Creates a new [`PermitPolicy`] with default (untrusted) settings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Classifies `tool_name` against the provided [`PermissionsConfig`].
    ///
    /// Evaluation order:
    /// 1. **Block** — if matched, always returns [`RiskTier::Block`].
    /// 2. **Auto**  — if matched (or session is trusted), returns
    ///    [`RiskTier::Auto`].
    /// 3. **Ask**   — if matched, returns [`RiskTier::Auto`] when
    ///    `trusted`, otherwise [`RiskTier::Ask`].
    /// 4. **Default** — unmatched tools fall to [`RiskTier::Ask`].
    pub fn check(&self, tool_name: &str, config: &PermissionsConfig) -> RiskTier {
        // Block always wins.
        if matches_any(&config.block, tool_name) {
            return RiskTier::Block;
        }

        // Explicitly auto-approved.
        if matches_any(&config.auto, tool_name) {
            return RiskTier::Auto;
        }

        // In the ask list — or anything unrecognized.
        if self.trusted {
            RiskTier::Auto
        } else {
            RiskTier::Ask
        }
    }

    /// Escalates `Ask`-tier tools to `Auto` for the rest of the session.
    pub fn trust_session(&mut self) {
        self.trusted = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> PermissionsConfig {
        PermissionsConfig::default()
    }

    #[test]
    fn auto_tools_pass() {
        let policy = PermitPolicy::new();
        let config = default_config();
        assert_eq!(policy.check("read_file", &config), RiskTier::Auto);
        assert_eq!(policy.check("build", &config), RiskTier::Auto);
    }

    #[test]
    fn glob_matching_works() {
        let policy = PermitPolicy::new();
        let config = default_config();
        assert_eq!(policy.check("lsp_hover", &config), RiskTier::Auto);
        assert_eq!(policy.check("lsp_completion", &config), RiskTier::Auto);
    }

    #[test]
    fn ask_tools_require_confirmation() {
        let policy = PermitPolicy::new();
        let config = default_config();
        assert_eq!(policy.check("write_file", &config), RiskTier::Ask);
        assert_eq!(policy.check("git_commit", &config), RiskTier::Ask);
    }

    #[test]
    fn block_tools_denied() {
        let policy = PermitPolicy::new();
        let config = default_config();
        assert_eq!(policy.check("git_push_force", &config), RiskTier::Block);
        assert_eq!(policy.check("shell_sudo", &config), RiskTier::Block);
    }

    #[test]
    fn block_overrides_trusted() {
        let mut policy = PermitPolicy::new();
        policy.trust_session();
        let config = default_config();
        assert_eq!(policy.check("git_push_force", &config), RiskTier::Block);
    }

    #[test]
    fn trusted_escalates_ask_to_auto() {
        let mut policy = PermitPolicy::new();
        let config = default_config();
        assert_eq!(policy.check("write_file", &config), RiskTier::Ask);
        policy.trust_session();
        assert_eq!(policy.check("write_file", &config), RiskTier::Auto);
    }

    #[test]
    fn unknown_tool_defaults_to_ask() {
        let policy = PermitPolicy::new();
        let config = default_config();
        assert_eq!(policy.check("totally_unknown_tool", &config), RiskTier::Ask);
    }
}
