use std::fs;
use std::path::Path;

use serde_json::{json, Value};

use super::cli::{
    authenticated_https_url, config_get, config_set, git_ok, git_ok_account, is_git_repo, run_git,
    uses_token_auth,
};
use super::secrets::detect_sensitive_files;
use super::status::apply_account_to_repo;
use super::types::{redact_token, PublishOptions};
use crate::github;

fn keep_empty_dirs(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name == ".git" || name == "node_modules" {
            continue;
        }
        let is_empty = fs::read_dir(&path)
            .map(|mut children| children.next().is_none())
            .unwrap_or(false);
        if is_empty {
            let _ = fs::write(path.join(".gitkeep"), "");
        } else {
            keep_empty_dirs(&path);
        }
    }
}

pub async fn publish_repo(options: PublishOptions) -> Value {
    let folder_path = options.folder_path.clone();
    let account = options.account.clone();
    let commit_message = options
        .commit_message
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Initial commit".to_string());
    let branch_name = options
        .branch_name
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "main".to_string());
    let create_new_remote = options.create_new_remote.unwrap_or(false);
    let remote_repo_name = options.remote_repo_name.clone().unwrap_or_default();
    let is_private = options.is_private.unwrap_or(false);
    let description = options.description.clone().unwrap_or_default();
    let bypass_secret_shield = options.bypass_secret_shield.unwrap_or(false);

    match publish_inner(
        &folder_path,
        &account,
        &commit_message,
        &branch_name,
        create_new_remote,
        &remote_repo_name,
        is_private,
        &description,
        bypass_secret_shield,
    )
    .await
    {
        Ok(value) => value,
        Err(error) => json!({
            "success": false,
            "error": redact_token(&error, account.pat_token.as_deref())
        }),
    }
}

async fn publish_inner(
    folder_path: &str,
    account: &super::types::GitAccount,
    commit_message: &str,
    branch_name: &str,
    create_new_remote: bool,
    remote_repo_name: &str,
    is_private: bool,
    description: &str,
    bypass_secret_shield: bool,
) -> Result<Value, String> {
    if !bypass_secret_shield {
        let status = git_ok(folder_path, &["status", "--porcelain=v1", "-uall"]).unwrap_or_default();
        let files: Vec<String> = status
            .lines()
            .filter(|line| line.len() >= 3)
            .map(|line| {
                let path = line[3..].trim();
                path.split_once(" -> ")
                    .map(|(_, renamed)| renamed.to_string())
                    .unwrap_or_else(|| path.to_string())
            })
            .collect();
        let detected = detect_sensitive_files(&files);
        if !detected.is_empty() {
            let secret_names = detected
                .iter()
                .map(|item| item.path.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return Ok(json!({
                "success": false,
                "blockedBySecretShield": true,
                "sensitiveFiles": detected,
                "error": format!("🛡️ Secret Shield Blocked: Sensitive file(s) ({secret_names}) detected. Add them to .gitignore before publishing to keep secrets safe.")
            }));
        }
    }

    if !is_git_repo(folder_path) {
        git_ok(folder_path, &["init"])?;
    }

    let mut target_remote_url = String::new();
    let mut repo_already_existed = false;

    if create_new_remote && !remote_repo_name.is_empty() {
        let token = account
            .pat_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                "Creating a new remote repository requires an account configured with a GitHub OAuth or PAT token.".to_string()
            })?;

        let create_res = github::create_repository(token, remote_repo_name, description, is_private).await;
        if create_res.get("success") != Some(&json!(true)) {
            let error = create_res
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("Failed to create repository on GitHub");
            if error.contains("name already exists on this account") {
                repo_already_existed = true;
                let username = account.username.clone().unwrap_or_default();
                target_remote_url = format!("https://github.com/{username}/{remote_repo_name}.git");
            } else {
                return Err(format!("GitHub Remote Creation Error: {error}"));
            }
        } else if let Some(repo) = create_res.get("repo") {
            target_remote_url = if account.auth_type.as_deref() == Some("ssh") {
                repo.get("cloneUrlSsh")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string()
            } else {
                repo.get("cloneUrlHttps")
                    .and_then(|value| value.as_str())
                    .unwrap_or("")
                    .to_string()
            };
        } else {
            return Err("GitHub returned no repository details.".to_string());
        }
    }

    let apply_result = apply_account_to_repo(
        folder_path,
        account,
        if target_remote_url.is_empty() {
            None
        } else {
            Some(target_remote_url.as_str())
        },
    );
    if apply_result.get("success") != Some(&json!(true)) {
        return Err(apply_result
            .get("error")
            .and_then(|value| value.as_str())
            .unwrap_or("Failed to configure repository account")
            .to_string());
    }

    let has_commits = run_git(folder_path, &["rev-parse", "--verify", "HEAD"])
        .map(|output| output.success)
        .unwrap_or(false);

    keep_empty_dirs(Path::new(folder_path));

    let status_before = git_ok(folder_path, &["status", "--porcelain=v1", "-uall"]).unwrap_or_default();
    if !has_commits && status_before.trim().is_empty() {
        let repo_name_final = if remote_repo_name.is_empty() {
            Path::new(folder_path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("project")
                .to_string()
        } else {
            remote_repo_name.to_string()
        };
        let readme_path = Path::new(folder_path).join("README.md");
        if !readme_path.exists() {
            fs::write(
                readme_path,
                format!("# {repo_name_final}\n\nProject initialized with DevKin Ops.\n"),
            )
            .map_err(|error| error.to_string())?;
        }
    }

    let current_status = git_ok(folder_path, &["status", "--porcelain=v1", "-uall"]).unwrap_or_default();
    let staged_exists = current_status.lines().any(|line| {
        line.chars()
            .next()
            .map(|ch| ch != ' ' && ch != '?')
            .unwrap_or(false)
    });
    let mut committed_new_files = false;
    if !current_status.trim().is_empty() || !has_commits {
        if !staged_exists || !has_commits {
            git_ok(folder_path, &["add", "."])?;
        }
        match git_ok_account(folder_path, &["commit", "-m", commit_message], Some(account)) {
            Ok(_) => {
                committed_new_files = true;
            }
            Err(error) => {
                if !has_commits {
                    return Err(error);
                }
            }
        }
    }

    let _ = run_git(folder_path, &["branch", "-M", branch_name]);

    let mut push_url = config_get(folder_path, "remote.origin.url");
    if push_url.is_empty() && target_remote_url.is_empty() {
        return Err("No remote origin URL configured. Please check \"Create new repository on GitHub\" or specify a remote origin.".to_string());
    }
    if push_url.is_empty() {
        push_url = target_remote_url.clone();
    }

    let mut is_up_to_date = false;
    let uses_token = uses_token_auth(Some(account), &push_url);
    let push_result = if uses_token {
        let authed = authenticated_https_url(&push_url, account)?;
        run_git(folder_path, &["push", &authed, branch_name])
    } else {
        run_git(folder_path, &["push", "-u", "origin", branch_name])
    }?;

    if push_result.success {
        let combined = format!("{}{}", push_result.stdout, push_result.stderr);
        if combined.contains("Everything up-to-date") || combined.contains("up to date") {
            is_up_to_date = true;
        }
        if uses_token {
            let _ = run_git(
                folder_path,
                &[
                    "update-ref",
                    &format!("refs/remotes/origin/{branch_name}"),
                    &format!("refs/heads/{branch_name}"),
                ],
            );
            let _ = config_set(folder_path, &format!("branch.{branch_name}.remote"), "origin");
            let _ = config_set(
                folder_path,
                &format!("branch.{branch_name}.merge"),
                &format!("refs/heads/{branch_name}"),
            );
        }
    } else {
        let error = push_result.combined_error("Failed to push");
        if error.contains("Everything up-to-date") || error.contains("up to date") {
            is_up_to_date = true;
        } else {
            return Err(error);
        }
    }

    let repo_name_final = if remote_repo_name.is_empty() {
        Path::new(folder_path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("project")
            .to_string()
    } else {
        remote_repo_name.to_string()
    };
    let username = account.username.clone().unwrap_or_default();
    let public_repo_url = format!("https://github.com/{username}/{repo_name_final}");
    let status_clean = git_ok(folder_path, &["status", "--porcelain=v1"])
        .map(|output| output.trim().is_empty())
        .unwrap_or(false);

    let user_msg = if create_new_remote && !repo_already_existed {
        format!("🚀 Successfully created new GitHub repository '{repo_name_final}' and published code!")
    } else if repo_already_existed {
        if !committed_new_files && (is_up_to_date || status_clean) {
            format!("Repository '{repo_name_final}' already exists on your GitHub account (@{username}) and all files are already up-to-date!")
        } else {
            format!("Repository '{repo_name_final}' already exists on your GitHub account (@{username}). Successfully pushed new changes!")
        }
    } else if !committed_new_files && (is_up_to_date || status_clean) {
        format!("All files are already published and up-to-date on GitHub (@{username}). No new changes to push!")
    } else {
        format!("Successfully pushed code to GitHub (@{username}/{repo_name_final})!")
    };

    Ok(json!({
        "success": true,
        "message": user_msg,
        "repoUrl": public_repo_url,
        "branchName": branch_name
    }))
}
