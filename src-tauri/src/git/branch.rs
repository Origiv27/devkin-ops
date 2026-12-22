use serde_json::{json, Value};

use super::cli::{folder_exists, git_ok, run_git};

pub fn validate_branch_name(name: &str) -> Result<String, String> {
    if name.trim().is_empty() {
        return Err("Branch name cannot be empty.".to_string());
    }
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > 100 {
        return Err("Branch name must be between 1 and 100 characters.".to_string());
    }
    if trimmed.starts_with('-') {
        return Err("Branch name cannot start with a hyphen (-).".to_string());
    }
    if trimmed.starts_with('/') || trimmed.ends_with('/') {
        return Err("Branch name cannot start or end with a slash (/).".to_string());
    }
    if trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err("Branch name cannot start or end with a dot (.).".to_string());
    }
    if trimmed.ends_with(".lock") {
        return Err("Branch name cannot end with .lock.".to_string());
    }
    if trimmed.contains("..") || trimmed.contains("//") || trimmed.contains("@{") {
        return Err("Branch name contains forbidden character sequences (.., //, or @{).".to_string());
    }
    if !trimmed
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '/' | '-'))
    {
        return Err("Branch name contains invalid characters. Use only letters, numbers, hyphens, underscores, dots, or slashes.".to_string());
    }
    Ok(trimmed.to_string())
}

fn list_branches(folder_path: &str) -> Result<(String, Vec<String>, Vec<String>, Vec<String>), String> {
    let output = git_ok(folder_path, &["branch", "-a"])?;
    let mut current = git_ok(folder_path, &["rev-parse", "--abbrev-ref", "HEAD"])
        .unwrap_or_else(|_| "main".to_string())
        .trim()
        .to_string();
    if current.is_empty() {
        current = "main".to_string();
    }

    let mut local = Vec::new();
    let mut remote = Vec::new();
    let mut all = Vec::new();

    for line in output.lines() {
        let cleaned = line.trim().trim_start_matches('*').trim();
        if cleaned.is_empty() {
            continue;
        }
        all.push(cleaned.to_string());
        if let Some(name) = cleaned.strip_prefix("remotes/origin/") {
            if name != "HEAD" && !remote.iter().any(|existing| existing == name) {
                remote.push(name.to_string());
            }
        } else if !cleaned.starts_with("remotes/") {
            local.push(cleaned.to_string());
        }
    }

    if local.is_empty() {
        local.push(current.clone());
    }

    Ok((current, local, remote, all))
}

pub fn get_branches(folder_path: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    let is_repo = run_git(folder_path, &["rev-parse", "--is-inside-work-tree"])
        .map(|output| output.success)
        .unwrap_or(false);
    if !is_repo {
        return json!({ "success": false, "error": "Not a git repository" });
    }

    match list_branches(folder_path) {
        Ok((current, local, remote, all)) => json!({
            "success": true,
            "current": current,
            "local": local,
            "remote": remote,
            "all": all
        }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

pub fn checkout_branch(folder_path: &str, branch_name: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    let clean_name = match validate_branch_name(branch_name) {
        Ok(name) => name,
        Err(error) => return json!({ "success": false, "error": error }),
    };

    match (|| -> Result<Value, String> {
        let (current, local, remote, _) = list_branches(folder_path)?;
        if current == clean_name {
            return Ok(json!({
                "success": true,
                "currentBranch": clean_name,
                "message": format!("Already on branch \"{clean_name}\"")
            }));
        }
        let is_local = local.iter().any(|name| name == &clean_name);
        let is_remote = remote.iter().any(|name| name == &clean_name);
        if !is_local && is_remote {
            git_ok(
                folder_path,
                &["checkout", "-b", &clean_name, "--track", &format!("origin/{clean_name}")],
            )?;
        } else {
            git_ok(folder_path, &["checkout", &clean_name])?;
        }
        let post = git_ok(folder_path, &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_else(|_| clean_name.clone())
            .trim()
            .to_string();
        Ok(json!({
            "success": true,
            "currentBranch": post,
            "message": format!("Switched to branch \"{post}\"")
        }))
    })() {
        Ok(value) => value,
        Err(error) => {
            if error.contains("local changes to the following files would be overwritten")
                || error.contains("Please commit your changes or stash them")
            {
                json!({
                    "success": false,
                    "dirtyTree": true,
                    "error": "Cannot switch branch: You have uncommitted changes that would be overwritten. Please commit, stash, or review your changes before switching."
                })
            } else {
                json!({ "success": false, "error": error })
            }
        }
    }
}

pub fn create_branch(folder_path: &str, branch_name: &str, checkout: bool) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    let clean_name = match validate_branch_name(branch_name) {
        Ok(name) => name,
        Err(error) => return json!({ "success": false, "error": error }),
    };

    match (|| -> Result<Value, String> {
        let (_, local, _, _) = list_branches(folder_path)?;
        if local.iter().any(|name| name == &clean_name) {
            return Ok(json!({ "success": false, "error": format!("Branch \"{clean_name}\" already exists.") }));
        }
        if checkout {
            git_ok(folder_path, &["checkout", "-b", &clean_name])?;
        } else {
            git_ok(folder_path, &["branch", &clean_name])?;
        }
        let post = git_ok(folder_path, &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_else(|_| clean_name.clone())
            .trim()
            .to_string();
        Ok(json!({
            "success": true,
            "currentBranch": post,
            "message": format!("Created and switched to branch \"{clean_name}\"")
        }))
    })() {
        Ok(value) => value,
        Err(error) => json!({ "success": false, "error": error }),
    }
}

#[cfg(test)]
mod tests {
    use super::validate_branch_name;

    #[test]
    fn rejects_invalid_branch_names() {
        assert!(validate_branch_name("").is_err());
        assert!(validate_branch_name("-bad").is_err());
        assert!(validate_branch_name("ok-name").is_ok());
    }
}
