//! Search tools — code grep, glob-find, match-count, and search-and-replace
//! using the [`ignore`] crate for gitignore-aware file walking.

use std::io::BufRead;

use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

use crate::{Tool, ToolContext, ToolOutput};

// ── SearchCode ──────────────────────────────────────────────────────────

/// Grep through project files using the `ignore` crate (respects
/// `.gitignore`, `.ignore`, etc.).
pub struct SearchCode;

#[async_trait]
impl Tool for SearchCode {
    fn name(&self) -> &str {
        "search_code"
    }

    fn description(&self) -> &str {
        "Search for a text pattern across project files (gitignore-aware)"
    }

    fn parameters(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "Text pattern to search for" },
                "path": { "type": "string", "description": "Directory to search (defaults to working dir)" },
                "case_sensitive": { "type": "boolean", "description": "Whether the search is case-sensitive" }
            },
            "required": ["query"]
        })
    }

    fn risk_tier(&self) -> RiskTier {
        RiskTier::Auto
    }

    fn is_read_only(&self) -> bool {
        true
    }

    async fn execute(
        &self,
        args: serde_json::Value,
        ctx: &ToolContext,
    ) -> anyhow::Result<ToolOutput> {
        let query = args["query"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing `query`"))?
            .to_string();
        let search_path = args["path"]
            .as_str()
            .map(|p| ctx.working_dir.join(p))
            .unwrap_or_else(|| ctx.working_dir.clone());
        let case_sensitive = args["case_sensitive"].as_bool().unwrap_or(true);

        // Run the potentially-blocking walk on a dedicated thread.
        let results = tokio::task::spawn_blocking(move || {
            search_files(&search_path, &query, case_sensitive)
        })
        .await??;

        if results.is_empty() {
            return Ok(ToolOutput::ok("No matches found"));
        }
        Ok(ToolOutput::ok(results.join("\n")))
    }
}

/// Walk the directory tree and grep each file.
fn search_files(
    root: &std::path::Path,
    query: &str,
    case_sensitive: bool,
) -> anyhow::Result<Vec<String>> {
    use ignore::WalkBuilder;

    let walker = WalkBuilder::new(root)
        .hidden(false)
        .git_ignore(true)
        .build();

    let query_lower = query.to_lowercase();
    let mut matches = Vec::new();
    const MAX_MATCHES: usize = 200;

    for entry in walker {
        if matches.len() >= MAX_MATCHES {
            matches.push(format!("... (truncated at {MAX_MATCHES} matches)"));
            break;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_some_and(|ft| ft.is_file()) {
            continue;
        }
        let path = entry.path();

        // Skip binary files heuristically
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let reader = std::io::BufReader::new(file);
        for (line_no, line) in reader.lines().enumerate() {
            if matches.len() >= MAX_MATCHES {
                break;
            }
            let line = match line {
                Ok(l) => l,
                Err(_) => break, // likely binary
            };
            let found = if case_sensitive {
                line.contains(query)
            } else {
                line.to_lowercase().contains(&query_lower)
            };
            if found {
                matches.push(format!(
                    "{}:{}:{}",
                    path.display(),
                    line_no + 1,
                    line.trim()
                ));
            }
        }
    }
    Ok(matches)
}

// ── GlobFiles ───────────────────────────────────────────────────────────

pub struct GlobFiles;

#[async_trait]
impl Tool for GlobFiles {
    fn name(&self) -> &str {
        "glob_files"
    }
    fn description(&self) -> &str {
        "Find files matching a glob pattern"
    }
    fn parameters(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "pattern": { "type": "string", "description": "Glob pattern (e.g. **/*.rs)" },
                "path": { "type": "string", "description": "Root directory" }
            },
            "required": ["pattern"]
        })
    }
    fn risk_tier(&self) -> RiskTier {
        RiskTier::Auto
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(
        &self,
        args: serde_json::Value,
        ctx: &ToolContext,
    ) -> anyhow::Result<ToolOutput> {
        let pattern = args["pattern"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing `pattern`"))?
            .to_string();
        let root = args["path"]
            .as_str()
            .map(|p| ctx.working_dir.join(p))
            .unwrap_or_else(|| ctx.working_dir.clone());

        let results = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<String>> {
            use ignore::WalkBuilder;
            let mut found = Vec::new();
            let walker = WalkBuilder::new(&root).git_ignore(true).build();
            for entry in walker {
                let entry = match entry {
                    Ok(e) => e,
                    Err(_) => continue,
                };
                if !entry.file_type().is_some_and(|ft| ft.is_file()) {
                    continue;
                }
                let name = entry.path().to_string_lossy();
                // Simple glob matching: check if filename matches pattern
                if glob_match(&pattern, &name) {
                    found.push(entry.path().display().to_string());
                }
                if found.len() >= 200 {
                    break;
                }
            }
            Ok(found)
        })
        .await??;

        if results.is_empty() {
            return Ok(ToolOutput::ok("No files matched"));
        }
        Ok(ToolOutput::ok(results.join("\n")))
    }
}

/// Minimal glob matching — supports `*` and `?` only.
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    glob_match_inner(&p, &t)
}

fn glob_match_inner(p: &[char], t: &[char]) -> bool {
    match (p.first(), t.first()) {
        (None, None) => true,
        (Some('*'), _) => {
            // '*' matches zero or more characters
            glob_match_inner(&p[1..], t) || (!t.is_empty() && glob_match_inner(p, &t[1..]))
        }
        (Some('?'), Some(_)) => glob_match_inner(&p[1..], &t[1..]),
        (Some(pc), Some(tc)) if *pc == *tc => glob_match_inner(&p[1..], &t[1..]),
        _ => false,
    }
}

// ── GrepCount ───────────────────────────────────────────────────────────

pub struct GrepCount;

#[async_trait]
impl Tool for GrepCount {
    fn name(&self) -> &str {
        "grep_count"
    }
    fn description(&self) -> &str {
        "Count the number of matches for a pattern across files"
    }
    fn parameters(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "Pattern to count" },
                "path": { "type": "string", "description": "Root directory" }
            },
            "required": ["query"]
        })
    }
    fn risk_tier(&self) -> RiskTier {
        RiskTier::Auto
    }
    fn is_read_only(&self) -> bool {
        true
    }
    async fn execute(
        &self,
        args: serde_json::Value,
        ctx: &ToolContext,
    ) -> anyhow::Result<ToolOutput> {
        let query = args["query"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing `query`"))?
            .to_string();
        let root = args["path"]
            .as_str()
            .map(|p| ctx.working_dir.join(p))
            .unwrap_or_else(|| ctx.working_dir.clone());

        let count = tokio::task::spawn_blocking(move || -> anyhow::Result<usize> {
            let results = search_files(&root, &query, true)?;
            Ok(results.len())
        })
        .await??;

        Ok(ToolOutput::ok(format!("{count} matches")))
    }
}

// ── SearchAndReplace ────────────────────────────────────────────────────

pub struct SearchAndReplace;

#[async_trait]
impl Tool for SearchAndReplace {
    fn name(&self) -> &str {
        "search_and_replace"
    }
    fn description(&self) -> &str {
        "Find and replace a pattern across multiple files"
    }
    fn parameters(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "query": { "type": "string", "description": "Text to find" },
                "replacement": { "type": "string", "description": "Replacement text" },
                "path": { "type": "string", "description": "Root directory" }
            },
            "required": ["query", "replacement"]
        })
    }
    fn risk_tier(&self) -> RiskTier {
        RiskTier::Ask
    }
    fn is_read_only(&self) -> bool {
        false
    }
    async fn execute(
        &self,
        args: serde_json::Value,
        ctx: &ToolContext,
    ) -> anyhow::Result<ToolOutput> {
        let query = args["query"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing `query`"))?
            .to_string();
        let replacement = args["replacement"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("missing `replacement`"))?
            .to_string();
        let root = args["path"]
            .as_str()
            .map(|p| ctx.working_dir.join(p))
            .unwrap_or_else(|| ctx.working_dir.clone());

        let modified = tokio::task::spawn_blocking(move || -> anyhow::Result<usize> {
            use ignore::WalkBuilder;
            let walker = WalkBuilder::new(&root).git_ignore(true).build();
            let mut count = 0usize;
            for entry in walker {
                let entry = match entry {
                    Ok(e) => e,
                    Err(_) => continue,
                };
                if !entry.file_type().is_some_and(|ft| ft.is_file()) {
                    continue;
                }
                let path = entry.path();
                let content = match std::fs::read_to_string(path) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                if content.contains(&query) {
                    let new = content.replace(&query, &replacement);
                    std::fs::write(path, new)?;
                    count += 1;
                }
            }
            Ok(count)
        })
        .await??;

        Ok(ToolOutput::ok(format!("Replaced in {modified} file(s)")))
    }
}

// ── Registration ────────────────────────────────────────────────────────

/// Register all search tools with the given [`ToolBus`].
pub fn register_all(bus: &mut super::ToolBus) {
    bus.register(Box::new(SearchCode));
    bus.register(Box::new(GlobFiles));
    bus.register(Box::new(GrepCount));
    bus.register(Box::new(SearchAndReplace));
}
