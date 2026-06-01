//! Filesystem tools — read, write, edit, create, delete, list, tree, stat,
//! diff, and line-count operations backed by `tokio::fs`.

use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;

use crate::{Tool, ToolContext, ToolOutput};

// ── Helper macro ────────────────────────────────────────────────────────

/// Define a tool struct with its constant metadata.
/// The caller must still `impl` the async `execute` method separately.
macro_rules! define_tool {
    ($name:ident, $tool_name:expr, $desc:expr, $risk:expr, $readonly:expr, $params:expr) => {
        pub struct $name;

        #[async_trait]
        impl Tool for $name {
            fn name(&self) -> &str {
                $tool_name
            }

            fn description(&self) -> &str {
                $desc
            }

            fn parameters(&self) -> serde_json::Value {
                $params
            }

            fn risk_tier(&self) -> RiskTier {
                $risk
            }

            fn is_read_only(&self) -> bool {
                $readonly
            }

            async fn execute(
                &self,
                args: serde_json::Value,
                ctx: &ToolContext,
            ) -> anyhow::Result<ToolOutput> {
                execute_impl(stringify!($name), args, ctx).await
            }
        }
    };
}

// ── Tool definitions ────────────────────────────────────────────────────

define_tool!(
    ReadFile,
    "read_file",
    "Read the contents of a file, optionally restricting to a line range",
    RiskTier::Auto,
    true,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path to the file to read" },
            "start_line": { "type": "integer", "description": "First line to include (1-indexed)" },
            "end_line": { "type": "integer", "description": "Last line to include (1-indexed, inclusive)" }
        },
        "required": ["path"]
    })
);

define_tool!(
    WriteFile,
    "write_file",
    "Overwrite a file with the given content",
    RiskTier::Ask,
    false,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path to the file" },
            "content": { "type": "string", "description": "New file content" }
        },
        "required": ["path", "content"]
    })
);

define_tool!(
    EditFile,
    "edit_file",
    "Replace a target string in a file with a replacement",
    RiskTier::Ask,
    false,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path to the file" },
            "target": { "type": "string", "description": "Text to find" },
            "replacement": { "type": "string", "description": "Text to substitute" }
        },
        "required": ["path", "target", "replacement"]
    })
);

define_tool!(
    CreateFile,
    "create_file",
    "Create a new file with the given content",
    RiskTier::Ask,
    false,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path for the new file" },
            "content": { "type": "string", "description": "Initial file content" }
        },
        "required": ["path", "content"]
    })
);

define_tool!(
    DeleteFile,
    "delete_file",
    "Delete a file from disk",
    RiskTier::Ask,
    false,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path to the file to delete" }
        },
        "required": ["path"]
    })
);

define_tool!(
    ListDir,
    "list_dir",
    "List immediate children of a directory",
    RiskTier::Auto,
    true,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Directory path" }
        },
        "required": ["path"]
    })
);

define_tool!(
    TreeDir,
    "tree_dir",
    "Recursive tree view of a directory",
    RiskTier::Auto,
    true,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Root directory" },
            "max_depth": { "type": "integer", "description": "Maximum recursion depth" }
        },
        "required": ["path"]
    })
);

define_tool!(
    StatFile,
    "stat_file",
    "Return file metadata (size, modified, permissions)",
    RiskTier::Auto,
    true,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path to the file" }
        },
        "required": ["path"]
    })
);

define_tool!(
    DiffFiles,
    "diff_files",
    "Compute a unified diff between two files",
    RiskTier::Auto,
    true,
    json!({
        "type": "object",
        "properties": {
            "path_a": { "type": "string", "description": "First file" },
            "path_b": { "type": "string", "description": "Second file" }
        },
        "required": ["path_a", "path_b"]
    })
);

define_tool!(
    LineCount,
    "line_count",
    "Count the number of lines in a file",
    RiskTier::Auto,
    true,
    json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": "Path to the file" }
        },
        "required": ["path"]
    })
);

// ── Implementations ─────────────────────────────────────────────────────

/// Resolve a path argument relative to the working directory.
fn resolve_path(ctx: &ToolContext, raw: &str) -> std::path::PathBuf {
    let p = std::path::Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        ctx.working_dir.join(p)
    }
}

/// Centralised dispatch so each tool struct stays lean.
async fn execute_impl(
    kind: &str,
    args: serde_json::Value,
    ctx: &ToolContext,
) -> anyhow::Result<ToolOutput> {
    match kind {
        "ReadFile" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let content = tokio::fs::read_to_string(&path).await?;
            let start = args["start_line"].as_u64().map(|n| n as usize);
            let end = args["end_line"].as_u64().map(|n| n as usize);

            let output = match (start, end) {
                (Some(s), Some(e)) => content
                    .lines()
                    .enumerate()
                    .filter(|(i, _)| {
                        let line_no = i + 1;
                        line_no >= s && line_no <= e
                    })
                    .map(|(i, l)| format!("{}: {l}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n"),
                (Some(s), None) => content
                    .lines()
                    .enumerate()
                    .filter(|(i, _)| i + 1 >= s)
                    .map(|(i, l)| format!("{}: {l}", i + 1))
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => content,
            };
            Ok(ToolOutput::ok(output))
        }
        "WriteFile" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let content = args["content"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `content`"))?;
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&path, content).await?;
            Ok(ToolOutput::ok(format!("Wrote {} bytes to {}", content.len(), path.display())))
        }
        "EditFile" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let target = args["target"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `target`"))?;
            let replacement = args["replacement"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `replacement`"))?;

            let content = tokio::fs::read_to_string(&path).await?;
            if !content.contains(target) {
                return Ok(ToolOutput::err(format!(
                    "Target text not found in {}",
                    path.display()
                )));
            }
            let new_content = content.replacen(target, replacement, 1);
            tokio::fs::write(&path, &new_content).await?;
            Ok(ToolOutput::ok(format!("Edited {}", path.display())))
        }
        "CreateFile" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let content = args["content"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `content`"))?;
            if path.exists() {
                return Ok(ToolOutput::err(format!(
                    "File already exists: {}",
                    path.display()
                )));
            }
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&path, content).await?;
            Ok(ToolOutput::ok(format!("Created {}", path.display())))
        }
        "DeleteFile" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            tokio::fs::remove_file(&path).await?;
            Ok(ToolOutput::ok(format!("Deleted {}", path.display())))
        }
        "ListDir" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let mut entries = tokio::fs::read_dir(&path).await?;
            let mut lines = Vec::new();
            while let Some(entry) = entries.next_entry().await? {
                let ft = entry.file_type().await?;
                let kind = if ft.is_dir() { "dir" } else { "file" };
                lines.push(format!("[{kind}] {}", entry.file_name().to_string_lossy()));
            }
            lines.sort();
            Ok(ToolOutput::ok(lines.join("\n")))
        }
        "TreeDir" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let max_depth = args["max_depth"].as_u64().unwrap_or(4) as usize;
            let mut buf = String::new();
            tree_walk(&path, "", max_depth, 0, &mut buf).await?;
            Ok(ToolOutput::ok(buf))
        }
        "StatFile" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let meta = tokio::fs::metadata(&path).await?;
            let info = json!({
                "size": meta.len(),
                "is_file": meta.is_file(),
                "is_dir": meta.is_dir(),
                "readonly": meta.permissions().readonly(),
            });
            Ok(ToolOutput::ok(serde_json::to_string_pretty(&info)?))
        }
        "DiffFiles" => {
            let path_a = resolve_path(
                ctx,
                args["path_a"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path_a`"))?,
            );
            let path_b = resolve_path(
                ctx,
                args["path_b"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path_b`"))?,
            );
            let a = tokio::fs::read_to_string(&path_a).await?;
            let b = tokio::fs::read_to_string(&path_b).await?;

            // Simple line-by-line diff output
            let a_lines: Vec<&str> = a.lines().collect();
            let b_lines: Vec<&str> = b.lines().collect();
            let mut diff = String::new();
            let max_len = a_lines.len().max(b_lines.len());
            for i in 0..max_len {
                match (a_lines.get(i), b_lines.get(i)) {
                    (Some(al), Some(bl)) if al != bl => {
                        diff.push_str(&format!("-{al}\n+{bl}\n"));
                    }
                    (Some(al), None) => {
                        diff.push_str(&format!("-{al}\n"));
                    }
                    (None, Some(bl)) => {
                        diff.push_str(&format!("+{bl}\n"));
                    }
                    _ => {} // equal
                }
            }
            if diff.is_empty() {
                diff = "Files are identical".to_string();
            }
            Ok(ToolOutput::ok(diff))
        }
        "LineCount" => {
            let path = resolve_path(
                ctx,
                args["path"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("missing `path`"))?,
            );
            let content = tokio::fs::read_to_string(&path).await?;
            let count = content.lines().count();
            Ok(ToolOutput::ok(format!("{count}")))
        }
        _ => Ok(ToolOutput::err(format!("Unknown fs tool: {kind}"))),
    }
}

/// Recursively build a tree string.
async fn tree_walk(
    path: &std::path::Path,
    prefix: &str,
    max_depth: usize,
    depth: usize,
    buf: &mut String,
) -> anyhow::Result<()> {
    if depth >= max_depth {
        return Ok(());
    }
    let mut entries = tokio::fs::read_dir(path).await?;
    let mut children = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        children.push(entry);
    }
    children.sort_by_key(|e| e.file_name());
    let count = children.len();
    for (i, entry) in children.iter().enumerate() {
        let is_last = i == count - 1;
        let connector = if is_last { "└── " } else { "├── " };
        let name = entry.file_name();
        let name = name.to_string_lossy();
        buf.push_str(&format!("{prefix}{connector}{name}\n"));
        if entry.file_type().await?.is_dir() {
            let next_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
            Box::pin(tree_walk(&entry.path(), &next_prefix, max_depth, depth + 1, buf)).await?;
        }
    }
    Ok(())
}

// ── Registration ────────────────────────────────────────────────────────

/// Register all filesystem tools with the given [`ToolBus`].
pub fn register_all(bus: &mut super::ToolBus) {
    bus.register(Box::new(ReadFile));
    bus.register(Box::new(WriteFile));
    bus.register(Box::new(EditFile));
    bus.register(Box::new(CreateFile));
    bus.register(Box::new(DeleteFile));
    bus.register(Box::new(ListDir));
    bus.register(Box::new(TreeDir));
    bus.register(Box::new(StatFile));
    bus.register(Box::new(DiffFiles));
    bus.register(Box::new(LineCount));
}
