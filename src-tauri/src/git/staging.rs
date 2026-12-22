use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::cli::{folder_exists, git_ok, run_git};

fn resolve_in_repo(folder_path: &str, file_path: &str) -> Result<PathBuf, String> {
    let folder = Path::new(folder_path)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(folder_path));
    let resolved = folder.join(file_path);
    if !resolved.starts_with(&folder) {
        return Err("Path traversal blocked: Cannot access files outside the repository".to_string());
    }
    Ok(resolved)
}

pub fn stage_file(folder_path: &str, file_path: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    if let Err(error) = resolve_in_repo(folder_path, file_path) {
        return json!({ "success": false, "error": error });
    }
    match git_ok(folder_path, &["add", "--", file_path]) {
        Ok(_) => json!({ "success": true, "filePath": file_path, "message": format!("Staged {file_path}") }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

pub fn unstage_file(folder_path: &str, file_path: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    if let Err(error) = resolve_in_repo(folder_path, file_path) {
        return json!({ "success": false, "error": error });
    }

    let has_head = run_git(folder_path, &["rev-parse", "--verify", "HEAD"])
        .map(|output| output.success)
        .unwrap_or(false);
    let result = if has_head {
        git_ok(folder_path, &["reset", "HEAD", "--", file_path])
    } else {
        git_ok(folder_path, &["rm", "--cached", "--", file_path])
    };
    match result {
        Ok(_) => json!({ "success": true, "filePath": file_path, "message": format!("Unstaged {file_path}") }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

pub fn stage_all(folder_path: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    match git_ok(folder_path, &["add", "."]) {
        Ok(_) => json!({ "success": true, "message": "All files staged" }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

pub fn unstage_all(folder_path: &str) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    match git_ok(folder_path, &["reset", "HEAD"]) {
        Ok(_) => json!({ "success": true, "message": "All files unstaged" }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}

pub fn discard_file_changes(folder_path: &str, file_path: &str, is_untracked: bool) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }
    let resolved = match resolve_in_repo(folder_path, file_path) {
        Ok(path) => path,
        Err(error) => return json!({ "success": false, "error": error }),
    };

    let result = (|| {
        if is_untracked {
            if resolved.exists() {
                if resolved.is_dir() {
                    fs::remove_dir_all(&resolved).map_err(|error| error.to_string())?;
                } else {
                    fs::remove_file(&resolved).map_err(|error| error.to_string())?;
                }
            }
        } else {
            let _ = run_git(folder_path, &["reset", "HEAD", "--", file_path]);
            git_ok(folder_path, &["checkout", "--", file_path])?;
        }
        Ok::<(), String>(())
    })();

    match result {
        Ok(()) => json!({ "success": true, "filePath": file_path, "message": format!("Discarded changes in {file_path}") }),
        Err(error) => json!({ "success": false, "error": error }),
    }
}
