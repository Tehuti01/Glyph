//! Git tools — thin wrappers around the `git` CLI via
//! [`tokio::process::Command`].

use async_trait::async_trait;
use glyph_config::permissions::RiskTier;
use serde_json::json;
use tokio::process::Command;

use crate::{Tool, ToolContext, ToolOutput};

// ── Helpers ─────────────────────────────────────────────────────────────

/// Run a git sub-command and capture its output.
async fn run_git(ctx: &ToolContext, args: &[&str]) -> anyhow::Result<ToolOutput> {
    let output = Command::new("git")
        .args(args)
        .current_dir(&ctx.working_dir)
        .output()
        .await?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if output.status.success() {
        let combined = if stderr.is_empty() {
            stdout
        } else {
            format!("{stdout}\n{stderr}")
        };
        Ok(ToolOutput::ok(combined))
    } else {
        Ok(ToolOutput::err(format!("{stdout}\n{stderr}")))
    }
}

// ── Macro ───────────────────────────────────────────────────────────────

macro_rules! git_tool {
    ($struct_name:ident, $tool_name:expr, $desc:expr, $risk:expr, $readonly:expr, $params:expr) => {
        pub struct $struct_name;

        #[async_trait]
        impl Tool for $struct_name {
            fn name(&self) -> &str { $tool_name }
            fn description(&self) -> &str { $desc }
            fn parameters(&self) -> serde_json::Value { $params }
            fn risk_tier(&self) -> RiskTier { $risk }
            fn is_read_only(&self) -> bool { $readonly }

            async fn execute(
                &self,
                args: serde_json::Value,
                ctx: &ToolContext,
            ) -> anyhow::Result<ToolOutput> {
                git_execute(stringify!($struct_name), args, ctx).await
            }
        }
    };
}

// ── Tool definitions ────────────────────────────────────────────────────

git_tool!(
    GitStatus, "git_status", "Show working-tree status",
    RiskTier::Auto, true,
    json!({ "type": "object", "properties": {}, "required": [] })
);

git_tool!(
    GitDiff, "git_diff", "Show unstaged changes (or diff between refs)",
    RiskTier::Auto, true,
    json!({
        "type": "object",
        "properties": {
            "ref_a": { "type": "string", "description": "First ref (optional)" },
            "ref_b": { "type": "string", "description": "Second ref (optional)" },
            "staged": { "type": "boolean", "description": "Show staged changes" }
        },
        "required": []
    })
);

git_tool!(
    GitLog, "git_log", "Show recent commit log",
    RiskTier::Auto, true,
    json!({
        "type": "object",
        "properties": {
            "max_count": { "type": "integer", "description": "Number of commits to show (default 20)" }
        },
        "required": []
    })
);

git_tool!(
    GitAdd, "git_add", "Stage files for commit",
    RiskTier::Ask, false,
    json!({
        "type": "object",
        "properties": {
            "paths": {
                "type": "array",
                "items": { "type": "string" },
                "description": "Files to stage (use [\".\"] for all)"
            }
        },
        "required": ["paths"]
    })
);

git_tool!(
    GitCommit, "git_commit", "Create a commit with the given message",
    RiskTier::Ask, false,
    json!({
        "type": "object",
        "properties": {
            "message": { "type": "string", "description": "Commit message" }
        },
        "required": ["message"]
    })
);

git_tool!(
    GitPush, "git_push", "Push commits to remote",
    RiskTier::Ask, false,
    json!({
        "type": "object",
        "properties": {
            "remote": { "type": "string", "description": "Remote name (default: origin)" },
            "branch": { "type": "string", "description": "Branch to push" }
        },
        "required": []
    })
);

git_tool!(
    GitPull, "git_pull", "Pull changes from remote",
    RiskTier::Ask, false,
    json!({
        "type": "object",
        "properties": {
            "remote": { "type": "string", "description": "Remote name (default: origin)" },
            "branch": { "type": "string", "description": "Branch to pull" }
        },
        "required": []
    })
);

git_tool!(
    GitBranchList, "git_branch_list", "List local and remote branches",
    RiskTier::Auto, true,
    json!({
        "type": "object",
        "properties": {
            "all": { "type": "boolean", "description": "Include remote branches" }
        },
        "required": []
    })
);

git_tool!(
    GitBranchSwitch, "git_branch_switch", "Switch to an existing branch or create a new one",
    RiskTier::Ask, false,
    json!({
        "type": "object",
        "properties": {
            "branch": { "type": "string", "description": "Branch name" },
            "create": { "type": "boolean", "description": "Create the branch if it doesn't exist" }
        },
        "required": ["branch"]
    })
);

git_tool!(
    GitCheckout, "git_checkout", "Checkout a ref (branch, tag, or commit)",
    RiskTier::Ask, false,
    json!({
        "type": "object",
        "properties": {
            "ref": { "type": "string", "description": "Branch, tag, or commit hash" }
        },
        "required": ["ref"]
    })
);

// ── Dispatch ────────────────────────────────────────────────────────────

async fn git_execute(
    kind: &str,
    args: serde_json::Value,
    ctx: &ToolContext,
) -> anyhow::Result<ToolOutput> {
    match kind {
        "GitStatus" => run_git(ctx, &["status", "--short"]).await,
        "GitDiff" => {
            let mut cmd_args = vec!["diff"];
            let staged = args["staged"].as_bool().unwrap_or(false);
            if staged {
                cmd_args.push("--cached");
            }
            // Collect owned strings so we can borrow them
            let ref_a_owned = args["ref_a"].as_str().map(|s| s.to_string());
            let ref_b_owned = args["ref_b"].as_str().map(|s| s.to_string());
            if let Some(ref a) = ref_a_owned {
                cmd_args.push(a);
            }
            if let Some(ref b) = ref_b_owned {
                cmd_args.push(b);
            }
            run_git(ctx, &cmd_args).await
        }
        "GitLog" => {
            let n = args["max_count"].as_u64().unwrap_or(20);
            let n_str = format!("-{n}");
            run_git(ctx, &["log", "--oneline", &n_str]).await
        }
        "GitAdd" => {
            let paths: Vec<String> = args["paths"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            let path_refs: Vec<&str> = paths.iter().map(|s| s.as_str()).collect();
            let mut cmd_args = vec!["add"];
            cmd_args.extend(path_refs);
            run_git(ctx, &cmd_args).await
        }
        "GitCommit" => {
            let msg = args["message"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `message`"))?;
            run_git(ctx, &["commit", "-m", msg]).await
        }
        "GitPush" => {
            let remote = args["remote"].as_str().unwrap_or("origin");
            let mut cmd_args = vec!["push", remote];
            let branch_owned = args["branch"].as_str().map(|s| s.to_string());
            if let Some(ref b) = branch_owned {
                cmd_args.push(b);
            }
            run_git(ctx, &cmd_args).await
        }
        "GitPull" => {
            let remote = args["remote"].as_str().unwrap_or("origin");
            let mut cmd_args = vec!["pull", remote];
            let branch_owned = args["branch"].as_str().map(|s| s.to_string());
            if let Some(ref b) = branch_owned {
                cmd_args.push(b);
            }
            run_git(ctx, &cmd_args).await
        }
        "GitBranchList" => {
            let all = args["all"].as_bool().unwrap_or(false);
            if all {
                run_git(ctx, &["branch", "-a"]).await
            } else {
                run_git(ctx, &["branch"]).await
            }
        }
        "GitBranchSwitch" => {
            let branch = args["branch"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `branch`"))?;
            let create = args["create"].as_bool().unwrap_or(false);
            if create {
                run_git(ctx, &["checkout", "-b", branch]).await
            } else {
                run_git(ctx, &["switch", branch]).await
            }
        }
        "GitCheckout" => {
            let reference = args["ref"]
                .as_str()
                .ok_or_else(|| anyhow::anyhow!("missing `ref`"))?;
            run_git(ctx, &["checkout", reference]).await
        }
        _ => Ok(ToolOutput::err(format!("Unknown git tool: {kind}"))),
    }
}

// ── Registration ────────────────────────────────────────────────────────

/// Register all git tools with the given [`ToolBus`].
pub fn register_all(bus: &mut super::ToolBus) {
    bus.register(Box::new(GitStatus));
    bus.register(Box::new(GitDiff));
    bus.register(Box::new(GitLog));
    bus.register(Box::new(GitAdd));
    bus.register(Box::new(GitCommit));
    bus.register(Box::new(GitPush));
    bus.register(Box::new(GitPull));
    bus.register(Box::new(GitBranchList));
    bus.register(Box::new(GitBranchSwitch));
    bus.register(Box::new(GitCheckout));
}
