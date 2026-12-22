use serde_json::{json, Value};

use super::cli::{
    authenticated_https_url, config_get, folder_exists, git_ok, run_git, uses_token_auth,
};
use super::status::get_folder_git_status;
use super::types::{redact_token, GitAccount};

pub fn sync_remote(folder_path: &str, account: Option<&GitAccount>) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }

    match sync_inner(folder_path, account) {
        Ok(value) => value,
        Err(error) => json!({
            "success": false,
            "error": redact_token(&error, account.and_then(|item| item.pat_token.as_deref()))
        }),
    }
}

fn sync_inner(folder_path: &str, account: Option<&GitAccount>) -> Result<Value, String> {
    let remotes = git_ok(folder_path, &["remote"]).unwrap_or_default();
    if !remotes.lines().any(|name| name.trim() == "origin") {
        return Ok(json!({
            "success": true,
            "hasRemote": false,
            "ahead": 0,
            "behind": 0,
            "message": "No remote configured"
        }));
    }

    let remote_url = config_get(folder_path, "remote.origin.url");
    let current_branch = git_ok(folder_path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_else(|_| "main".to_string())
        .trim()
        .to_string();

    if uses_token_auth(account, &remote_url) {
        let account = account.unwrap();
        let authed = authenticated_https_url(&remote_url, account)?;
        git_ok(
            folder_path,
            &[
                "fetch",
                &authed,
                &format!("refs/heads/{current_branch}:refs/remotes/origin/{current_branch}"),
            ],
        )?;
    } else {
        git_ok(folder_path, &["fetch", "origin", &current_branch])?;
    }

    let status = get_folder_git_status(folder_path);
    Ok(json!({
        "success": true,
        "hasRemote": true,
        "ahead": status.get("ahead").cloned().unwrap_or(json!(0)),
        "behind": status.get("behind").cloned().unwrap_or(json!(0)),
        "currentBranch": current_branch,
        "tracking": status.get("tracking").cloned().unwrap_or(Value::Null)
    }))
}

pub fn pull_repo(folder_path: &str, account: Option<&GitAccount>, branch_name: Option<&str>) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }

    match pull_inner(folder_path, account, branch_name) {
        Ok(value) => value,
        Err(error) => json!({
            "success": false,
            "error": redact_token(&error, account.and_then(|item| item.pat_token.as_deref()))
        }),
    }
}

fn pull_inner(
    folder_path: &str,
    account: Option<&GitAccount>,
    branch_name: Option<&str>,
) -> Result<Value, String> {
    let status = get_folder_git_status(folder_path);
    if status.get("isClean") == Some(&json!(false)) {
        let count = status
            .get("totalUncommitted")
            .and_then(|value| value.as_u64())
            .unwrap_or(0);
        return Ok(json!({
            "success": false,
            "dirtyTree": true,
            "error": format!("Cannot pull with uncommitted local changes ({count} modified/untracked files). Please commit or stash your work first to prevent data loss.")
        }));
    }

    let current_branch = branch_name
        .filter(|value| !value.is_empty())
        .map(|value| value.to_string())
        .or_else(|| {
            status
                .get("currentBranch")
                .and_then(|value| value.as_str())
                .map(|value| value.to_string())
        })
        .unwrap_or_else(|| "main".to_string());

    let remote_url = config_get(folder_path, "remote.origin.url");
    if remote_url.is_empty() {
        return Ok(json!({ "success": false, "error": "No remote origin configured to pull from." }));
    }

    let pull_output = if uses_token_auth(account, &remote_url) {
        let authed = authenticated_https_url(&remote_url, account.unwrap())?;
        run_git(folder_path, &["pull", &authed, &current_branch])?
    } else {
        run_git(folder_path, &["pull", "origin", &current_branch])?
    };

    if !pull_output.success {
        return Err(pull_output.combined_error("Failed to pull changes from remote"));
    }

    let post_status = get_folder_git_status(folder_path);
    let combined = format!("{}{}", pull_output.stdout, pull_output.stderr);
    let already = combined.contains("Already up to date") || combined.contains("Already up-to-date");
    let files_updated = if already { 0 } else { 1 };

    Ok(json!({
        "success": true,
        "summary": { "changes": files_updated, "insertions": 0, "deletions": 0 },
        "files": [],
        "ahead": post_status.get("ahead").cloned().unwrap_or(json!(0)),
        "behind": post_status.get("behind").cloned().unwrap_or(json!(0)),
        "message": if already {
            "Already up-to-date with remote!".to_string()
        } else {
            "Successfully pulled remote changes!".to_string()
        }
    }))
}
