//! Plan management for the GLYPH agent kernel.
//!
//! When the agent operates in **Planning** mode it produces a
//! structured, numbered plan that the user must approve before
//! execution begins. This module owns the data structures and
//! parsing logic for those plans.

use serde::{Deserialize, Serialize};

// ── Step status ─────────────────────────────────────────────────

/// Status of a single step in an execution plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStepStatus {
    /// Not yet started — ▸
    Pending,
    /// Currently executing — ⟳
    Running,
    /// Finished successfully — ✓
    Complete,
    /// Finished with error — ✗
    Failed,
    /// Intentionally skipped — ⊘
    Skipped,
}

impl PlanStepStatus {
    /// Unicode glyph representing this status.
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Pending => "▸",
            Self::Running => "⟳",
            Self::Complete => "✓",
            Self::Failed => "✗",
            Self::Skipped => "⊘",
        }
    }
}

// ── Plan step ───────────────────────────────────────────────────

/// A single step in an execution plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    /// Zero-based index within the plan.
    pub index: usize,
    /// Human-readable description of what this step does.
    pub description: String,
    /// Optional tool name that may be invoked during this step.
    pub tool_hint: Option<String>,
    /// Current lifecycle status.
    pub status: PlanStepStatus,
}

// ── Plan ────────────────────────────────────────────────────────

/// An ordered sequence of steps that the agent proposes to execute.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    /// Short title summarising the plan's goal.
    pub title: String,
    /// Ordered steps.
    pub steps: Vec<PlanStep>,
}

impl Plan {
    /// Attempt to parse a numbered plan from free-form model output.
    ///
    /// Recognised formats:
    /// ```text
    /// 1. Do the first thing
    /// 2. Do the second thing [tool: read_file]
    /// ```
    ///
    /// Returns `None` if no numbered lines are found.
    pub fn parse_from_text(text: &str) -> Option<Self> {
        let mut steps = Vec::new();
        let mut title = String::from("Plan");

        for line in text.lines() {
            let trimmed = line.trim();

            // Detect a title line (e.g., "## Plan: Refactor auth")
            if (trimmed.starts_with('#') || trimmed.starts_with("**"))
                && steps.is_empty()
            {
                title = trimmed
                    .trim_start_matches('#')
                    .trim_start_matches('*')
                    .trim()
                    .to_string();
                continue;
            }

            // Match numbered step: "1. description" or "1) description"
            if let Some(rest) = Self::strip_numbered_prefix(trimmed) {
                let (description, tool_hint) = Self::extract_tool_hint(rest);
                steps.push(PlanStep {
                    index: steps.len(),
                    description,
                    tool_hint,
                    status: PlanStepStatus::Pending,
                });
            }
        }

        if steps.is_empty() {
            None
        } else {
            Some(Self { title, steps })
        }
    }

    /// Render the plan for terminal display, showing status glyphs.
    pub fn format_display(&self) -> String {
        use std::fmt::Write;
        let mut buf = String::new();
        writeln!(buf, "╭─ {} ─╮", self.title).ok();
        for step in &self.steps {
            let hint = step
                .tool_hint
                .as_deref()
                .map(|t| format!(" [{}]", t))
                .unwrap_or_default();
            writeln!(
                buf,
                "│ {} {}. {}{}",
                step.status.glyph(),
                step.index + 1,
                step.description,
                hint,
            )
            .ok();
        }
        writeln!(buf, "╰{}╯", "─".repeat(self.title.len() + 4)).ok();
        buf
    }

    /// Update the status of a step by index.
    ///
    /// No-op if `index` is out of bounds.
    pub fn mark_step(&mut self, index: usize, status: PlanStepStatus) {
        if let Some(step) = self.steps.get_mut(index) {
            step.status = status;
        }
    }

    /// Returns the first step that is still [`PlanStepStatus::Pending`]
    /// or [`PlanStepStatus::Running`].
    pub fn current_step(&self) -> Option<&PlanStep> {
        self.steps.iter().find(|s| {
            matches!(s.status, PlanStepStatus::Pending | PlanStepStatus::Running)
        })
    }

    /// `true` when every step is either `Complete`, `Failed`, or
    /// `Skipped`.
    pub fn is_complete(&self) -> bool {
        self.steps.iter().all(|s| {
            matches!(
                s.status,
                PlanStepStatus::Complete | PlanStepStatus::Failed | PlanStepStatus::Skipped
            )
        })
    }

    // ── private helpers ─────────────────────────────────────────

    /// Strip a leading `N.` or `N)` prefix and return the remainder.
    fn strip_numbered_prefix(s: &str) -> Option<&str> {
        let bytes = s.as_bytes();
        let mut i = 0;

        // Consume digits.
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == 0 {
            return None;
        }

        // Expect `.` or `)`.
        if i < bytes.len() && (bytes[i] == b'.' || bytes[i] == b')') {
            i += 1;
        } else {
            return None;
        }

        Some(s[i..].trim_start())
    }

    /// Extract an optional `[tool: name]` hint from a step
    /// description.
    fn extract_tool_hint(s: &str) -> (String, Option<String>) {
        if let Some(start) = s.find("[tool:") {
            let before = s[..start].trim().to_string();
            let after = &s[start + 6..];
            if let Some(end) = after.find(']') {
                let tool = after[..end].trim().to_string();
                return (before, Some(tool));
            }
        }
        // Also try `[name]` at the very end.
        if let (Some(start), true) = (s.rfind('['), s.ends_with(']')) {
            let before = s[..start].trim().to_string();
            let tool = s[start + 1..s.len() - 1].trim().to_string();
            if !tool.is_empty() && !tool.contains(' ') {
                return (before, Some(tool));
            }
        }
        (s.to_string(), None)
    }
}

// ── tests ───────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_simple_plan() {
        let text = "\
## Refactor auth module

1. Read the existing auth code [tool: read_file]
2. Identify duplicated logic
3. Extract shared helpers [tool: write_file]
4. Run tests [tool: bash]
";
        let plan = Plan::parse_from_text(text).expect("should parse");
        assert_eq!(plan.title, "Refactor auth module");
        assert_eq!(plan.steps.len(), 4);
        assert_eq!(plan.steps[0].tool_hint.as_deref(), Some("read_file"));
        assert_eq!(plan.steps[1].tool_hint, None);
        assert!(!plan.is_complete());
    }

    #[test]
    fn parse_no_plan_returns_none() {
        let text = "This is just a regular response with no numbered steps.";
        assert!(Plan::parse_from_text(text).is_none());
    }

    #[test]
    fn lifecycle() {
        let mut plan = Plan::parse_from_text("1. a\n2. b\n3. c").unwrap();
        assert_eq!(plan.current_step().unwrap().index, 0);

        plan.mark_step(0, PlanStepStatus::Complete);
        assert_eq!(plan.current_step().unwrap().index, 1);

        plan.mark_step(1, PlanStepStatus::Failed);
        plan.mark_step(2, PlanStepStatus::Skipped);
        assert!(plan.is_complete());
    }

    #[test]
    fn format_display_smoke() {
        let plan = Plan::parse_from_text("1. first\n2. second").unwrap();
        let output = plan.format_display();
        assert!(output.contains('▸'));
        assert!(output.contains("first"));
    }
}
