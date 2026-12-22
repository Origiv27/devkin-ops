use std::process::Command;

use serde_json::{json, Value};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

fn is_allowed_external_url(url: &str) -> bool {
    url::Url::parse(url)
        .map(|parsed| parsed.scheme() == "https")
        .unwrap_or(false)
}

pub fn open_external_url(app: &AppHandle, url: &str) -> Value {
    if !is_allowed_external_url(url) {
        return json!({ "success": false, "error": "Only HTTPS URLs can be opened." });
    }
    match app.opener().open_url(url.trim(), None::<&str>) {
        Ok(()) => json!({ "success": true }),
        Err(error) => json!({ "success": false, "error": error.to_string() }),
    }
}

pub async fn select_folder(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder);
    });
    rx.await.ok().flatten().and_then(|path| path.into_path().ok()).map(|path| path.to_string_lossy().to_string())
}

pub async fn select_ssh_file(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title("Select Private SSH Key File")
        .pick_file(move |file| {
            let _ = tx.send(file);
        });
    rx.await.ok().flatten().and_then(|path| path.into_path().ok()).map(|path| path.to_string_lossy().to_string())
}

pub fn open_in_folder(app: &AppHandle, folder_path: &str) -> Value {
    if folder_path.is_empty() {
        return json!({ "success": false, "error": "No folder path specified" });
    }
    match app.opener().open_path(folder_path, None::<&str>) {
        Ok(()) => json!({ "success": true }),
        Err(error) => json!({ "success": false, "error": error.to_string() }),
    }
}

pub fn open_in_vscode(folder_path: &str) -> Value {
    if folder_path.is_empty() {
        return json!({ "success": false, "error": "No folder path specified" });
    }

    let mut command = if cfg!(target_os = "windows") {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "code", folder_path]);
        cmd
    } else {
        let mut cmd = Command::new("code");
        cmd.arg(folder_path);
        cmd
    };

    match command.status() {
        Ok(status) if status.success() => json!({ "success": true }),
        _ => json!({
            "success": false,
            "error": "VS Code command line (\"code\") not found in system PATH. Please ensure the \"code\" command is installed."
        }),
    }
}
