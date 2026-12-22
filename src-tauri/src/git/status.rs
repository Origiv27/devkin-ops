use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use super::cli::{config_get, config_set, folder_exists, git_ok, is_git_repo, run_git};
use super::secrets::detect_sensitive_files;
use super::types::GitAccount;

pub fn strip_credentials_from_remote_url(remote_url: &str) -> String {
    if remote_url.is_empty() || !remote_url.starts_with("https://") {
        return remote_url.to_string();
    }

    match url::Url::parse(remote_url) {
        Ok(mut parsed) => {
            let _ = parsed.set_username("");
            let _ = parsed.set_password(None);
            parsed.to_string().trim_end_matches('/').to_string()
        }
        Err(_) => {
            let stripped = regex::Regex::new(r"^https://[^@]+@")
                .ok()
                .map(|re| re.replace(remote_url, "https://").to_string())
                .unwrap_or_else(|| remote_url.to_string());
            stripped
        }
    }
}

fn set_remote_origin_inner(folder_path: &str, remote_url: &str) -> Result<(), String> {
    let remotes = git_ok(folder_path, &["remote"])?;
    let origin_exists = remotes.lines().any(|name| name.trim() == "origin");
    if origin_exists {
        git_ok(folder_path, &["remote", "set-url", "origin", remote_url])?;
    } else {
        git_ok(folder_path, &["remote", "add", "origin", remote_url])?;
    }
    Ok(())
}

pub fn unlink_remote(folder_path: &str, remote_name: &str) -> Value {
    let remote_name = if remote_name.is_empty() { "origin" } else { remote_name };
    match (|| {
        let remotes = git_ok(folder_path, &["remote"])?;
        if remotes.lines().any(|name| name.trim() == remote_name) {
            git_ok(folder_path, &["remote", "remove", remote_name])?;
        }
        Ok::<(), String>(())
    })() {
        Ok(()) => json!({ "success": true }),
        Err(error) => json!({
            "success": false,
            "error": if error.is_empty() {
                format!("Failed to unlink remote {remote_name}")
            } else {
                error
            }
        }),
    }
}

pub fn apply_account_to_repo(
    folder_path: &str,
    account: &GitAccount,
    remote_url_override: Option<&str>,
) -> Value {
    match apply_account_inner(folder_path, account, remote_url_override) {
        Ok(()) => json!({ "success": true }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

fn apply_account_inner(
    folder_path: &str,
    account: &GitAccount,
    remote_url_override: Option<&str>,
) -> Result<(), String> {
    let git_user_name = account
        .name
        .as_deref()
        .filter(|value| !value.is_empty())
        .or(account.username.as_deref());
    if let Some(name) = git_user_name {
        config_set(folder_path, "user.name", name)?;
    }
    if let Some(email) = account.email.as_deref().filter(|value| !value.is_empty()) {
        config_set(folder_path, "user.email", email)?;
    }

    if let Some(remote) = remote_url_override.filter(|value| !value.is_empty()) {
        set_remote_origin_inner(folder_path, &strip_credentials_from_remote_url(remote))?;
    }

    if account.auth_type.as_deref() == Some("ssh") {
        if let Some(key_path) = account.ssh_key_path.as_deref().filter(|value| !value.is_empty()) {
            let ssh_cmd = format!(
                "ssh -i \"{}\" -o StrictHostKeyChecking=accept-new",
                key_path.replace('\\', "/")
            );
            config_set(folder_path, "core.sshCommand", &ssh_cmd)?;
        }
    } else if matches!(account.auth_type.as_deref(), Some("pat") | Some("oauth"))
        && account
            .pat_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_some()
    {
        let _ = run_git(folder_path, &["config", "--local", "--unset", "core.sshCommand"]);
        let current_remote = remote_url_override
            .filter(|value| !value.is_empty())
            .map(|value| value.to_string())
            .unwrap_or_else(|| config_get(folder_path, "remote.origin.url"));
        if !current_remote.is_empty() {
            set_remote_origin_inner(folder_path, &strip_credentials_from_remote_url(&current_remote))?;
        }
    }

    Ok(())
}

pub fn init_repo(folder_path: &str) -> Value {
    match git_ok(folder_path, &["init"]) {
        Ok(_) => json!({ "success": true }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

struct ParsedStatus {
    current: String,
    tracking: Option<String>,
    ahead: u32,
    behind: u32,
    files: Vec<StatusFile>,
}

struct StatusFile {
    path: String,
    index: char,
    working_dir: char,
}

fn parse_porcelain(output: &str) -> ParsedStatus {
    let mut current = "main".to_string();
    let mut tracking = None;
    let mut ahead = 0;
    let mut behind = 0;
    let mut files = Vec::new();

    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            let mut branch_part = rest;
            if let Some((head, counts)) = rest.split_once(" [") {
                branch_part = head;
                let counts = counts.trim_end_matches(']');
                for piece in counts.split(',') {
                    let piece = piece.trim();
                    if let Some(value) = piece.strip_prefix("ahead ") {
                        ahead = value.parse().unwrap_or(0);
                    } else if let Some(value) = piece.strip_prefix("behind ") {
                        behind = value.parse().unwrap_or(0);
                    }
                }
            }
            if let Some((local, remote)) = branch_part.split_once("...") {
                current = local.to_string();
                tracking = Some(remote.to_string());
            } else if branch_part.starts_with("HEAD (no branch)") {
                current = "HEAD".to_string();
            } else if !branch_part.is_empty() {
                current = branch_part.to_string();
            }
            continue;
        }

        if line.len() < 3 {
            continue;
        }
        let mut chars = line.chars();
        let index = chars.next().unwrap_or(' ');
        let working_dir = chars.next().unwrap_or(' ');
        let path_part = line[3..].trim();
        let path = if let Some((_, renamed)) = path_part.split_once(" -> ") {
            renamed.to_string()
        } else {
            path_part.to_string()
        };
        files.push(StatusFile {
            path,
            index,
            working_dir,
        });
    }

    ParsedStatus {
        current,
        tracking,
        ahead,
        behind,
        files,
    }
}

pub fn get_folder_git_status(folder_path: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }

    let folder_name = Path::new(folder_path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project")
        .to_string();

    if !is_git_repo(folder_path) {
        let mut sensitive_files = Vec::new();
        if let Ok(entries) = fs::read_dir(folder_path) {
            let names: Vec<String> = entries
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .collect();
            sensitive_files = detect_sensitive_files(&names);
        }
        return json!({
            "success": true,
            "isGitRepo": false,
            "folderPath": folder_path,
            "folderName": folder_name,
            "hasSensitiveFiles": !sensitive_files.is_empty(),
            "sensitiveFiles": sensitive_files
        });
    }

    let output = match run_git(folder_path, &["status", "--porcelain=v1", "-b", "-uall"]) {
        Ok(output) if output.success => output.stdout,
        Ok(output) => {
            return json!({ "success": false, "error": output.combined_error("Failed to inspect Git status") });
        }
        Err(error) => return json!({ "success": false, "error": error }),
    };

    let status = parse_porcelain(&output);
    let changes: Vec<Value> = status
        .files
        .iter()
        .map(|file| {
            let status_code = format!("{}{}", file.index, file.working_dir);
            let change_type = if status_code.contains('D') {
                "deleted"
            } else if status_code.contains('?') || status_code.contains('A') {
                "added"
            } else {
                "modified"
            };
            let staged = file.index != ' ' && file.index != '?';
            let is_untracked = file.index == '?' || file.working_dir == '?';
            json!({
                "path": file.path,
                "type": change_type,
                "status": if status_code.trim().is_empty() { "M".to_string() } else { status_code },
                "staged": staged,
                "isUntracked": is_untracked
            })
        })
        .collect();

    let file_paths: Vec<String> = status.files.iter().map(|file| file.path.clone()).collect();
    let sensitive_files = detect_sensitive_files(&file_paths);
    let staged_count = status
        .files
        .iter()
        .filter(|file| file.index != ' ' && file.index != '?')
        .count();
    let modified_count = status
        .files
        .iter()
        .filter(|file| file.working_dir == 'M' || file.index == 'M')
        .count();
    let not_added_count = status
        .files
        .iter()
        .filter(|file| file.index == '?' || file.working_dir == '?')
        .count();
    let added = changes.iter().filter(|change| change["type"] == "added").count();
    let modified = changes.iter().filter(|change| change["type"] == "modified").count();
    let deleted = changes.iter().filter(|change| change["type"] == "deleted").count();

    json!({
        "success": true,
        "isGitRepo": true,
        "folderPath": folder_path,
        "folderName": folder_name,
        "currentBranch": status.current,
        "stagedCount": staged_count,
        "modifiedCount": modified_count,
        "notAddedCount": not_added_count,
        "totalUncommitted": status.files.len(),
        "changes": changes,
        "changeCounts": { "added": added, "modified": modified, "deleted": deleted },
        "hasSensitiveFiles": !sensitive_files.is_empty(),
        "sensitiveFiles": sensitive_files,
        "ahead": status.ahead,
        "behind": status.behind,
        "tracking": status.tracking,
        "userName": config_get(folder_path, "user.name"),
        "userEmail": config_get(folder_path, "user.email"),
        "remoteUrl": config_get(folder_path, "remote.origin.url"),
        "isClean": status.files.is_empty()
    })
}

#[cfg(test)]
mod tests {
    use super::strip_credentials_from_remote_url;

    #[test]
    fn strips_https_credentials() {
        let cleaned = strip_credentials_from_remote_url("https://user:token@github.com/org/repo.git");
        assert_eq!(cleaned, "https://github.com/org/repo.git");
    }
}
