//! Thinking mode management for the GLYPH agent kernel.
//!
//! GLYPH exposes three "thinking" levels to the user, each
//! corresponding to a different extended-thinking token budget.
//! The [`ThinkingManager`] translates the user-facing level into
//! the provider-specific [`ThinkingConfig`] and accumulates the
//! thinking trace for the current turn.

use glyph_providers::types::ThinkingConfig;

use super::ThinkingLevel;

/// Manages thinking mode state and the per-turn thinking trace.
pub struct ThinkingManager {
    /// Accumulated thinking blocks for the current turn.
    pub trace: Vec<String>,
    /// Current thinking level.
    level: ThinkingLevel,
}

impl ThinkingManager {
    /// Create a new manager at the given level with an empty trace.
    pub fn new(level: ThinkingLevel) -> Self {
        Self {
            trace: Vec::new(),
            level,
        }
    }

    /// Change the thinking level.
    pub fn set_level(&mut self, level: ThinkingLevel) {
        self.level = level;
    }

    /// Read the current thinking level.
    pub fn level(&self) -> &ThinkingLevel {
        &self.level
    }

    /// Convert the current level to a provider-agnostic
    /// [`ThinkingConfig`] suitable for inclusion in a
    /// [`ChatRequest`].
    pub fn to_provider_config(&self) -> ThinkingConfig {
        match self.level {
            ThinkingLevel::Off => ThinkingConfig {
                enabled: false,
                budget_tokens: 0,
            },
            ThinkingLevel::Normal => ThinkingConfig {
                enabled: true,
                budget_tokens: Self::NORMAL_BUDGET,
            },
            ThinkingLevel::Deep => ThinkingConfig {
                enabled: true,
                budget_tokens: Self::DEEP_BUDGET,
            },
        }
    }

    /// Returns the token budget for the current level.
    ///
    /// | Level  | Budget |
    /// |--------|--------|
    /// | Off    | 0      |
    /// | Normal | 4 096  |
    /// | Deep   | 32 768 |
    pub fn budget_tokens(&self) -> usize {
        match self.level {
            ThinkingLevel::Off => 0,
            ThinkingLevel::Normal => Self::NORMAL_BUDGET,
            ThinkingLevel::Deep => Self::DEEP_BUDGET,
        }
    }

    /// Append a fragment of thinking text to the current turn trace.
    pub fn append_trace(&mut self, text: &str) {
        // If the trace is empty, start a new block; otherwise
        // append to the last block (streaming deltas are
        // contiguous).
        if let Some(last) = self.trace.last_mut() {
            last.push_str(text);
        } else {
            self.trace.push(text.to_string());
        }
    }

    /// Start a new thinking block in the trace.
    pub fn new_trace_block(&mut self) {
        self.trace.push(String::new());
    }

    /// Clear the trace for a new turn.
    pub fn clear_trace(&mut self) {
        self.trace.clear();
    }

    /// Unicode glyph representing the current thinking level.
    ///
    /// - Off → `○`
    /// - Normal → `◑`
    /// - Deep → `●`
    pub fn display_glyph(&self) -> &str {
        match self.level {
            ThinkingLevel::Off => "○",
            ThinkingLevel::Normal => "◑",
            ThinkingLevel::Deep => "●",
        }
    }

    // ── constants ───────────────────────────────────────────────

    const NORMAL_BUDGET: usize = 4_096;
    const DEEP_BUDGET: usize = 32_768;
}

// ── tests ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_values() {
        let off = ThinkingManager::new(ThinkingLevel::Off);
        assert_eq!(off.budget_tokens(), 0);

        let normal = ThinkingManager::new(ThinkingLevel::Normal);
        assert_eq!(normal.budget_tokens(), 4_096);

        let deep = ThinkingManager::new(ThinkingLevel::Deep);
        assert_eq!(deep.budget_tokens(), 32_768);
    }

    #[test]
    fn glyphs() {
        assert_eq!(ThinkingManager::new(ThinkingLevel::Off).display_glyph(), "○");
        assert_eq!(ThinkingManager::new(ThinkingLevel::Normal).display_glyph(), "◑");
        assert_eq!(ThinkingManager::new(ThinkingLevel::Deep).display_glyph(), "●");
    }

    #[test]
    fn trace_accumulation() {
        let mut tm = ThinkingManager::new(ThinkingLevel::Normal);
        tm.new_trace_block();
        tm.append_trace("hello ");
        tm.append_trace("world");
        assert_eq!(tm.trace.len(), 1);
        assert_eq!(tm.trace[0], "hello world");

        tm.new_trace_block();
        tm.append_trace("second block");
        assert_eq!(tm.trace.len(), 2);

        tm.clear_trace();
        assert!(tm.trace.is_empty());
    }

    #[test]
    fn provider_config() {
        let tm = ThinkingManager::new(ThinkingLevel::Deep);
        let cfg = tm.to_provider_config();
        assert!(cfg.enabled);
        assert_eq!(cfg.budget_tokens, 32_768);
    }
}
