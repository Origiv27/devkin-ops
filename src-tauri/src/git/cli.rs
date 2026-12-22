use std::path::Path;
use std::process::Command;

use super::types::GitAccount;

pub struct GitOutput {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

impl GitOutput {
    pub fn combined_error(&self, fallback: &str) -> String {
        let stderr = self.stderr.trim();
        let stdout = self.stdout.trim();
        if !stderr.is_empty() {
            stderr.to_string()
        } else if !stdout.is_empty() {
            stdout.to_string()
        } else {
            fallback.to_string()
        }
    }
}

pub fn run_git(folder: &str, args: &[&str]) -> Result<GitOutput, String> {
    run_git_with_account(folder, args, None)
}

pub fn run_git_with_account(
    folder: &str,
    args: &[&str],
    account: Option<&GitAccount>,
) -> Result<GitOutput, String> {
    let mut command = Command::new("git");
    command
        .args(args)
        .current_dir(folder)
        .env("GIT_TERMINAL_PROMPT", "0");

    if let Some(account) = account {
        if account.auth_type.as_deref() == Some("ssh") {
            if let Some(key_path) = account.ssh_key_path.as_deref().filter(|value| !value.is_empty()) {
                let normalized = key_path.replace('\\', "/");
                command.env(
                    "GIT_SSH_COMMAND",
                    format!("ssh -i \"{normalized}\" -o StrictHostKeyChecking=accept-new"),
                );
            }
        }
    }

    let output = command
        .output()
        .map_err(|error| format!("Failed to run git: {error}"))?;

    Ok(GitOutput {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}

pub fn git_ok(folder: &str, args: &[&str]) -> Result<String, String> {
    let output = run_git(folder, args)?;
    if output.success {
        Ok(output.stdout)
    } else {
        Err(output.combined_error("Git command failed"))
    }
}

pub fn git_ok_account(folder: &str, args: &[&str], account: Option<&GitAccount>) -> Result<String, String> {
    let output = run_git_with_account(folder, args, account)?;
    if output.success {
        Ok(output.stdout)
    } else {
        Err(output.combined_error("Git command failed"))
    }
}

pub fn folder_exists(folder: &str) -> bool {
    Path::new(folder).exists()
}

pub fn is_git_repo(folder: &str) -> bool {
    Path::new(folder).join(".git").exists()
}

pub fn config_get(folder: &str, key: &str) -> String {
    run_git(folder, &["config", "--local", "--get", key])
        .ok()
        .filter(|output| output.success)
        .map(|output| output.stdout.trim().to_string())
        .unwrap_or_default()
}

pub fn config_set(folder: &str, key: &str, value: &str) -> Result<(), String> {
    git_ok(folder, &["config", "--local", key, value]).map(|_| ())
}

pub fn authenticated_https_url(remote_url: &str, account: &GitAccount) -> Result<String, String> {
    let token = account
        .pat_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Missing GitHub token".to_string())?;
    let mut parsed = url::Url::parse(remote_url).map_err(|error| error.to_string())?;
    let username = account
        .username
        .as_deref()
        .filter(|value| !value.is_empty())
        .unwrap_or("x-access-token");
    parsed
        .set_username(username)
        .map_err(|_| "Failed to set remote username".to_string())?;
    parsed
        .set_password(Some(token))
        .map_err(|_| "Failed to set remote token".to_string())?;
    Ok(parsed.to_string())
}

pub fn uses_token_auth(account: Option<&GitAccount>, remote_url: &str) -> bool {
    let Some(account) = account else {
        return false;
    };
    matches!(account.auth_type.as_deref(), Some("pat") | Some("oauth"))
        && account
            .pat_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .is_some()
        && remote_url.starts_with("https://")
}
