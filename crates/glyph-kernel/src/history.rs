//! Conversation history management for the GLYPH agent kernel.
//!
//! Maintains a rolling window of [`ChatMessage`]s that fits within
//! the model's context window, automatically truncating the oldest
//! messages (except the first) when the budget is exceeded.

use glyph_providers::types::{ChatMessage, ContentBlock, Role};

/// Manages the conversation history for an agent session.
///
/// Keeps a chronological list of [`ChatMessage`]s and ensures the
/// total estimated token count never exceeds the configured context
/// window limit.
pub struct ConversationHistory {
    /// Ordered list of messages in this conversation.
    messages: Vec<ChatMessage>,
    /// Maximum token budget (model context window).
    max_tokens: usize,
}

impl ConversationHistory {
    /// Creates a new, empty conversation history with the given token
    /// budget.
    pub fn new(max_tokens: usize) -> Self {
        Self {
            messages: Vec::new(),
            max_tokens,
        }
    }

    /// Appends a user message containing a single text block.
    pub fn add_user_message(&mut self, text: &str) {
        self.messages.push(ChatMessage {
            role: Role::User,
            content: vec![ContentBlock::Text {
                text: text.to_string(),
            }],
        });
        self.truncate_to_fit();
    }

    /// Appends an assistant message with arbitrary content blocks
    /// (text, thinking, tool_use, etc.).
    pub fn add_assistant_message(&mut self, blocks: Vec<ContentBlock>) {
        self.messages.push(ChatMessage {
            role: Role::Assistant,
            content: blocks,
        });
        self.truncate_to_fit();
    }

    /// Appends a tool result message in response to a previous
    /// `tool_use` block.
    pub fn add_tool_result(&mut self, tool_use_id: &str, result: &str, is_error: bool) {
        self.messages.push(ChatMessage {
            role: Role::User,
            content: vec![ContentBlock::ToolResult {
                tool_use_id: tool_use_id.to_string(),
                content: result.to_string(),
                is_error,
            }],
        });
        self.truncate_to_fit();
    }

    /// Returns a slice over all messages in the history.
    pub fn messages(&self) -> &[ChatMessage] {
        &self.messages
    }

    /// Clears the entire conversation history.
    pub fn clear(&mut self) {
        self.messages.clear();
    }

    /// Returns the number of messages currently stored.
    pub fn len(&self) -> usize {
        self.messages.len()
    }

    /// Returns `true` if the history contains no messages.
    pub fn is_empty(&self) -> bool {
        self.messages.is_empty()
    }

    /// Rough token estimate: 4 UTF-8 bytes ≈ 1 token.
    ///
    /// This is intentionally conservative — it's good enough for
    /// deciding when to truncate, and avoids pulling in a full
    /// tokenizer dependency.
    pub fn estimate_tokens(&self) -> usize {
        self.messages
            .iter()
            .map(|msg| {
                msg.content
                    .iter()
                    .map(|block| Self::block_char_len(block))
                    .sum::<usize>()
            })
            .sum::<usize>()
            / 4
    }

    /// Removes the oldest messages (except the very first, which
    /// typically contains critical context or the system-injected
    /// user prompt) until the estimated token count fits within
    /// `max_tokens`.
    pub fn truncate_to_fit(&mut self) {
        while self.messages.len() > 1 && self.estimate_tokens() > self.max_tokens {
            // Remove the second message (index 1), preserving the first.
            self.messages.remove(1);
        }
    }

    // ── helpers ──────────────────────────────────────────────────

    /// Returns the character length of a single content block for
    /// token estimation purposes.
    fn block_char_len(block: &ContentBlock) -> usize {
        match block {
            ContentBlock::Text { text } => text.len(),
            ContentBlock::Thinking { thinking } => thinking.len(),
            ContentBlock::ToolUse { name, input, .. } => name.len() + input.len(),
            ContentBlock::ToolResult { content, .. } => content.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_history() {
        let h = ConversationHistory::new(8192);
        assert!(h.is_empty());
        assert_eq!(h.len(), 0);
        assert_eq!(h.estimate_tokens(), 0);
    }

    #[test]
    fn add_and_count() {
        let mut h = ConversationHistory::new(100_000);
        h.add_user_message("hello world");
        h.add_assistant_message(vec![ContentBlock::Text {
            text: "hi there".into(),
        }]);
        assert_eq!(h.len(), 2);
    }

    #[test]
    fn truncation_preserves_first() {
        // Very small budget forces truncation.
        let mut h = ConversationHistory::new(5);
        h.add_user_message("first — must survive");
        // These should be dropped during truncation.
        for i in 0..10 {
            h.add_user_message(&format!("filler message number {i} with some padding text"));
        }
        // The first message must always remain.
        assert!(!h.is_empty());
        assert_eq!(h.messages()[0].content[0], ContentBlock::Text {
            text: "first — must survive".to_string(),
        });
    }
}
