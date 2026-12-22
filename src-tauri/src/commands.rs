use serde_json::Value;
use tauri::AppHandle;

use crate::git::branch::{checkout_branch, create_branch, get_branches};
use crate::git::diff::get_file_diff;
use crate::git::publish::publish_repo;
use crate::git::secrets::add_to_gitignore;
use crate::git::staging::{discard_file_changes, stage_all, stage_file, unstage_all, unstage_file};
use crate::git::status::{apply_account_to_repo, get_folder_git_status, init_repo, unlink_remote};
use crate::git::sync::{pull_repo, sync_remote};
use crate::git::types::{GitAccount, PublishOptions};
use crate::github;
use crate::os;
use crate::storage;

#[tauri::command]
pub fn open_external_url(app: AppHandle, url: String) -> Value {
    os::open_external_url(&app, &url)
}

#[tauri::command]
pub async fn select_folder(app: AppHandle) -> Option<String> {
    os::select_folder(app).await
}

#[tauri::command]
pub async fn select_ssh_file(app: AppHandle) -> Option<String> {
    os::select_ssh_file(app).await
}

#[tauri::command]
pub fn open_in_folder(app: AppHandle, folder_path: String) -> Value {
    os::open_in_folder(&app, &folder_path)
}

#[tauri::command]
pub fn open_in_vscode(folder_path: String) -> Value {
    os::open_in_vscode(&folder_path)
}

#[tauri::command]
pub fn get_accounts() -> Value {
    storage::get_accounts()
}

#[tauri::command]
pub fn save_account(account: Value) -> Value {
    storage::save_account(account)
}

#[tauri::command]
pub fn delete_account(account_id: String) -> Value {
    storage::delete_account(&account_id)
}

#[tauri::command]
pub fn set_active_account(account_id: String) -> Value {
    storage::set_active_account(&account_id)
}

#[tauri::command]
pub fn get_recent_projects() -> Vec<String> {
    storage::get_recent_projects()
}

#[tauri::command]
pub fn add_recent_project(folder_path: String) -> Vec<String> {
    storage::add_recent_project(&folder_path)
}

#[tauri::command]
pub fn remove_recent_project(folder_path: String) -> Vec<String> {
    storage::remove_recent_project(&folder_path)
}

#[tauri::command]
pub fn clear_recent_projects() -> Vec<String> {
    storage::clear_recent_projects()
}

#[tauri::command]
pub async fn validate_pat_token(token: String) -> Value {
    github::validate_token(&token).await
}

#[tauri::command]
pub async fn start_device_flow() -> Value {
    github::start_device_flow().await
}

#[tauri::command]
pub async fn poll_device_token(device_code: String) -> Value {
    github::poll_device_token(&device_code).await
}

#[tauri::command]
pub async fn list_repositories(payload: Option<Value>) -> Value {
    let token = storage::resolve_account_token(payload.as_ref());
    let per_page = payload
        .as_ref()
        .and_then(|value| value.get("perPage"))
        .and_then(|value| value.as_u64())
        .unwrap_or(100) as u32;
    let page = payload
        .as_ref()
        .and_then(|value| value.get("page"))
        .and_then(|value| value.as_u64())
        .unwrap_or(1) as u32;
    github::list_repositories(&token, per_page, page).await
}

#[tauri::command]
pub async fn delete_repository(payload: Value) -> Value {
    let token = storage::resolve_account_token(Some(&payload));
    let owner = payload.get("owner").and_then(|value| value.as_str()).unwrap_or("");
    let repo = payload.get("repo").and_then(|value| value.as_str()).unwrap_or("");
    github::delete_repository(&token, owner, repo).await
}

#[tauri::command]
pub async fn check_repo_exists(payload: Value) -> Value {
    let token = storage::resolve_account_token(Some(&payload));
    let owner = payload.get("owner").and_then(|value| value.as_str()).unwrap_or("");
    let repo = payload.get("repo").and_then(|value| value.as_str()).unwrap_or("");
    github::check_repo_exists(&token, owner, repo).await
}

#[tauri::command]
pub fn get_git_status(folder_path: String) -> Value {
    get_folder_git_status(&folder_path)
}

#[tauri::command]
pub fn init_git_repo(folder_path: String) -> Value {
    init_repo(&folder_path)
}

#[tauri::command]
pub fn apply_account_to_repo_cmd(folder_path: String, account: GitAccount) -> Value {
    apply_account_to_repo(&folder_path, &account, None)
}

#[tauri::command]
pub async fn publish_repo_cmd(options: PublishOptions) -> Value {
    publish_repo(options).await
}

#[tauri::command]
pub fn unlink_remote_cmd(payload: Value) -> Value {
    let folder_path = if let Some(path) = payload.as_str() {
        path.to_string()
    } else {
        payload
            .get("folderPath")
            .and_then(|value| value.as_str())
            .unwrap_or("")
            .to_string()
    };
    let remote_name = payload
        .get("remoteName")
        .and_then(|value| value.as_str())
        .unwrap_or("origin");
    unlink_remote(&folder_path, remote_name)
}

#[tauri::command]
pub fn add_to_gitignore_cmd(folder_path: String, patterns: Vec<String>) -> Value {
    add_to_gitignore(&folder_path, &patterns)
}

#[tauri::command]
pub fn sync_remote_cmd(folder_path: String, account: Option<GitAccount>) -> Value {
    sync_remote(&folder_path, account.as_ref())
}

#[tauri::command]
pub fn pull_repo_cmd(folder_path: String, account: Option<GitAccount>, branch_name: Option<String>) -> Value {
    pull_repo(&folder_path, account.as_ref(), branch_name.as_deref())
}

#[tauri::command]
pub fn get_branches_cmd(folder_path: String) -> Value {
    get_branches(&folder_path)
}

#[tauri::command]
pub fn checkout_branch_cmd(folder_path: String, branch_name: String) -> Value {
    checkout_branch(&folder_path, &branch_name)
}

#[tauri::command]
pub fn create_branch_cmd(folder_path: String, branch_name: String, checkout: Option<bool>) -> Value {
    create_branch(&folder_path, &branch_name, checkout.unwrap_or(true))
}

#[tauri::command]
pub fn get_file_diff_cmd(folder_path: String, file_path: String, staged: Option<bool>) -> Value {
    get_file_diff(&folder_path, &file_path, staged.unwrap_or(false))
}

#[tauri::command]
pub fn stage_file_cmd(folder_path: String, file_path: String) -> Value {
    stage_file(&folder_path, &file_path)
}

#[tauri::command]
pub fn unstage_file_cmd(folder_path: String, file_path: String) -> Value {
    unstage_file(&folder_path, &file_path)
}

#[tauri::command]
pub fn stage_all_cmd(folder_path: String) -> Value {
    stage_all(&folder_path)
}

#[tauri::command]
pub fn unstage_all_cmd(folder_path: String) -> Value {
    unstage_all(&folder_path)
}

#[tauri::command]
pub fn discard_file_changes_cmd(folder_path: String, file_path: String, is_untracked: Option<bool>) -> Value {
    discard_file_changes(&folder_path, &file_path, is_untracked.unwrap_or(false))
}
