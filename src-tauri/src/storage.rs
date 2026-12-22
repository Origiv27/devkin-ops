use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::{json, Value};

static STORAGE_LOCK: Mutex<()> = Mutex::new(());

fn storage_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        let appdata = std::env::var("APPDATA").unwrap_or_else(|_| {
            dirs_home()
                .join("AppData")
                .join("Roaming")
                .to_string_lossy()
                .to_string()
        });
        PathBuf::from(appdata).join("devkin-ops")
    } else if cfg!(target_os = "macos") {
        dirs_home()
            .join("Library")
            .join("Application Support")
            .join("devkin-ops")
    } else {
        let config_home = std::env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| dirs_home().join(".config"));
        config_home.join("devkin-ops")
    }
}

fn dirs_home() -> PathBuf {
    std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn file_path() -> PathBuf {
    storage_dir().join("gitman_accounts.json")
}

fn legacy_file_path() -> PathBuf {
    storage_dir().join("gitmulti_accounts.json")
}

fn ensure_file_exists() {
    let dir = storage_dir();
    let _ = fs::create_dir_all(&dir);
    let path = file_path();
    if !path.exists() {
        let legacy = legacy_file_path();
        if legacy.exists() {
            let _ = fs::copy(&legacy, &path);
        }
        if !path.exists() {
            let initial = json!({ "accounts": [], "activeAccountId": null });
            let _ = fs::write(&path, serde_json::to_string_pretty(&initial).unwrap_or_default());
        }
    }
}

fn read_data() -> Value {
    ensure_file_exists();
    match fs::read_to_string(file_path()) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_else(|_| json!({ "accounts": [], "activeAccountId": null })),
        Err(_) => json!({ "accounts": [], "activeAccountId": null }),
    }
}

fn write_data(data: &Value) -> bool {
    ensure_file_exists();
    fs::write(
        file_path(),
        serde_json::to_string_pretty(data).unwrap_or_else(|_| "{}".to_string()),
    )
    .is_ok()
}

fn accounts_mut(data: &mut Value) -> &mut Vec<Value> {
    if !data.get("accounts").map(|value| value.is_array()).unwrap_or(false) {
        data["accounts"] = json!([]);
    }
    data["accounts"].as_array_mut().unwrap()
}

pub fn get_accounts() -> Value {
    let _guard = STORAGE_LOCK.lock().unwrap();
    let data = read_data();
    json!({
        "accounts": data.get("accounts").cloned().unwrap_or_else(|| json!([])),
        "activeAccountId": data.get("activeAccountId").cloned().unwrap_or(Value::Null)
    })
}

pub fn save_account(account: Value) -> Value {
    let _guard = STORAGE_LOCK.lock().unwrap();
    let mut data = read_data();
    let account_id = account.get("id").cloned();
    {
        let accounts = accounts_mut(&mut data);
        if let Some(id) = account_id.as_ref() {
            if let Some(existing) = accounts.iter_mut().find(|item| item.get("id") == Some(id)) {
                if let (Some(existing_obj), Some(new_obj)) = (existing.as_object_mut(), account.as_object()) {
                    for (key, value) in new_obj {
                        existing_obj.insert(key.clone(), value.clone());
                    }
                }
            } else {
                accounts.push(account.clone());
            }
        } else {
            accounts.push(account.clone());
        }
    }

    let active = data.get("activeAccountId").cloned().unwrap_or(Value::Null);
    let accounts_len = data.get("accounts").and_then(|value| value.as_array()).map(|items| items.len()).unwrap_or(0);
    if active.is_null() || accounts_len == 1 {
        if let Some(id) = account.get("id").cloned() {
            data["activeAccountId"] = id;
        }
    }

    write_data(&data);
    data
}

pub fn delete_account(account_id: &str) -> Value {
    let _guard = STORAGE_LOCK.lock().unwrap();
    let mut data = read_data();
    {
        let accounts = accounts_mut(&mut data);
        accounts.retain(|item| item.get("id").and_then(|value| value.as_str()) != Some(account_id));
    }
    let active = data
        .get("activeAccountId")
        .and_then(|value| value.as_str())
        .unwrap_or("");
    if active == account_id {
        let next = data
            .get("accounts")
            .and_then(|value| value.as_array())
            .and_then(|items| items.first())
            .and_then(|item| item.get("id").cloned())
            .unwrap_or(Value::Null);
        data["activeAccountId"] = next;
    }
    write_data(&data);
    data
}

pub fn set_active_account(account_id: &str) -> Value {
    let _guard = STORAGE_LOCK.lock().unwrap();
    let mut data = read_data();
    data["activeAccountId"] = json!(account_id);
    write_data(&data);
    data
}

pub fn get_recent_projects() -> Vec<String> {
    let _guard = STORAGE_LOCK.lock().unwrap();
    read_data()
        .get("recentProjects")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|value| value.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn add_recent_project(folder_path: &str) -> Vec<String> {
    if folder_path.is_empty() {
        return get_recent_projects();
    }
    let _guard = STORAGE_LOCK.lock().unwrap();
    let mut data = read_data();
    let mut recent = data
        .get("recentProjects")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|value| value.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    recent.retain(|path| path != folder_path);
    recent.insert(0, folder_path.to_string());
    recent.truncate(5);
    data["recentProjects"] = json!(recent);
    write_data(&data);
    recent
}

pub fn remove_recent_project(folder_path: &str) -> Vec<String> {
    let _guard = STORAGE_LOCK.lock().unwrap();
    let mut data = read_data();
    let mut recent = data
        .get("recentProjects")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(|value| value.to_string()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    recent.retain(|path| path != folder_path);
    data["recentProjects"] = json!(recent);
    write_data(&data);
    recent
}

pub fn clear_recent_projects() -> Vec<String> {
    let _guard = STORAGE_LOCK.lock().unwrap();
    let mut data = read_data();
    data["recentProjects"] = json!([]);
    write_data(&data);
    Vec::new()
}

pub fn resolve_account_token(payload: Option<&Value>) -> String {
    if let Some(token) = payload
        .and_then(|value| value.get("token"))
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        return token.to_string();
    }

    let data = get_accounts();
    let accounts = data
        .get("accounts")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();

    if let Some(account_id) = payload
        .and_then(|value| value.get("accountId"))
        .and_then(|value| value.as_str())
    {
        if let Some(account) = accounts.iter().find(|item| item.get("id").and_then(|value| value.as_str()) == Some(account_id))
        {
            if let Some(token) = account.get("patToken").and_then(|value| value.as_str()) {
                return token.trim().to_string();
            }
        }
    }

    let active_id = data.get("activeAccountId").and_then(|value| value.as_str());
    let active = accounts
        .iter()
        .find(|item| item.get("id").and_then(|value| value.as_str()) == active_id)
        .or_else(|| accounts.first());
    active
        .and_then(|item| item.get("patToken"))
        .and_then(|value| value.as_str())
        .map(|value| value.trim().to_string())
        .unwrap_or_default()
}
