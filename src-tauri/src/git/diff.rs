use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::cli::{folder_exists, run_git};
use super::types::DiffLine;

const BINARY_EXTENSIONS: &[&str] = &[
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".svg", ".bmp", ".tiff", ".pdf", ".zip",
    ".tar", ".gz", ".7z", ".rar", ".exe", ".dll", ".so", ".dylib", ".bin", ".mp3", ".mp4", ".wav",
    ".mov", ".avi", ".mkv", ".woff", ".woff2", ".ttf", ".eot", ".lockb", ".pyc", ".class", ".jar",
    ".vsix",
];

pub fn parse_unified_diff(diff_text: &str) -> (u32, u32, Vec<DiffLine>) {
    let mut lines = Vec::new();
    let mut additions = 0;
    let mut deletions = 0;
    let mut old_line = 0;
    let mut new_line = 0;

    for line in diff_text.split('\n') {
        let line = line.trim_end_matches('\r');
        if line.starts_with("---")
            || line.starts_with("+++")
            || line.starts_with("diff --git")
            || line.starts_with("index ")
        {
            continue;
        }
        if line.starts_with("@@") {
            if let Some(caps) = regex::Regex::new(r"@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@")
                .ok()
                .and_then(|re| re.captures(line))
            {
                old_line = caps[1].parse().unwrap_or(0);
                new_line = caps[2].parse().unwrap_or(0);
            }
            lines.push(DiffLine {
                line_type: "header".into(),
                text: line.to_string(),
                old_line_number: None,
                new_line_number: None,
            });
            continue;
        }
        if let Some(text) = line.strip_prefix('+') {
            additions += 1;
            lines.push(DiffLine {
                line_type: "add".into(),
                text: text.to_string(),
                old_line_number: None,
                new_line_number: Some(new_line),
            });
            new_line += 1;
        } else if let Some(text) = line.strip_prefix('-') {
            deletions += 1;
            lines.push(DiffLine {
                line_type: "del".into(),
                text: text.to_string(),
                old_line_number: Some(old_line),
                new_line_number: None,
            });
            old_line += 1;
        } else if let Some(text) = line.strip_prefix(' ') {
            lines.push(DiffLine {
                line_type: "normal".into(),
                text: text.to_string(),
                old_line_number: Some(old_line),
                new_line_number: Some(new_line),
            });
            old_line += 1;
            new_line += 1;
        }
    }

    (additions, deletions, lines)
}

fn resolve_in_repo(folder_path: &str, file_path: &str) -> Result<PathBuf, String> {
    let folder = Path::new(folder_path)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(folder_path));
    let resolved = folder.join(file_path);
    let resolved_canon = resolved.canonicalize().unwrap_or(resolved.clone());
    if !resolved_canon.starts_with(&folder) && !resolved.starts_with(&folder) {
        return Err("Path traversal blocked: Cannot access files outside the repository".to_string());
    }
    Ok(resolved)
}

pub fn get_file_diff(folder_path: &str, file_path: &str, staged: bool) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "filePath": file_path, "additions": 0, "deletions": 0, "lines": [], "error": "Folder does not exist" });
    }
    if file_path.is_empty() {
        return json!({ "success": false, "filePath": "", "additions": 0, "deletions": 0, "lines": [], "error": "File path cannot be empty" });
    }

    let resolved = match resolve_in_repo(folder_path, file_path) {
        Ok(path) => path,
        Err(error) => {
            return json!({ "success": false, "filePath": file_path, "additions": 0, "deletions": 0, "lines": [], "error": error });
        }
    };

    let ext = Path::new(file_path)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{}", value.to_lowercase()))
        .unwrap_or_default();
    if BINARY_EXTENSIONS.contains(&ext.as_str()) {
        return json!({
            "success": true,
            "filePath": file_path,
            "isBinary": true,
            "additions": 0,
            "deletions": 0,
            "lines": [],
            "message": "Binary file cannot be viewed as a text diff."
        });
    }

    if resolved.exists() {
        if let Ok(meta) = fs::metadata(&resolved) {
            if meta.len() > 2 * 1024 * 1024 {
                return json!({
                    "success": true,
                    "filePath": file_path,
                    "isTooLarge": true,
                    "additions": 0,
                    "deletions": 0,
                    "lines": [],
                    "message": "File size exceeds 2MB limit. Diff viewing is disabled to prevent browser freezing."
                });
            }
        }
    }

    let diff_output = if staged {
        run_git(folder_path, &["diff", "--cached", "--", file_path])
    } else {
        run_git(folder_path, &["diff", "--", file_path])
    };

    match diff_output {
        Ok(output) if output.success || !output.stdout.trim().is_empty() => {
            let raw = output.stdout;
            if !raw.trim().is_empty() {
                let (additions, deletions, lines) = parse_unified_diff(&raw);
                return json!({
                    "success": true,
                    "filePath": file_path,
                    "additions": additions,
                    "deletions": deletions,
                    "lines": lines,
                    "raw": raw
                });
            }
        }
        Ok(output) => {
            return json!({
                "success": false,
                "filePath": file_path,
                "additions": 0,
                "deletions": 0,
                "lines": [],
                "error": output.combined_error("Failed to generate file diff")
            });
        }
        Err(error) => {
            return json!({
                "success": false,
                "filePath": file_path,
                "additions": 0,
                "deletions": 0,
                "lines": [],
                "error": error
            });
        }
    }

    if resolved.exists() {
        if let Ok(content) = fs::read_to_string(&resolved) {
            let raw_lines: Vec<&str> = content.split('\n').map(|line| line.trim_end_matches('\r')).collect();
            let mut lines = vec![DiffLine {
                line_type: "header".into(),
                text: format!("@@ -0,0 +1,{} @@ (New file)", raw_lines.len()),
                old_line_number: None,
                new_line_number: None,
            }];
            for (idx, text) in raw_lines.iter().enumerate() {
                lines.push(DiffLine {
                    line_type: "add".into(),
                    text: (*text).to_string(),
                    old_line_number: None,
                    new_line_number: Some((idx as u32) + 1),
                });
            }
            return json!({
                "success": true,
                "filePath": file_path,
                "additions": raw_lines.len(),
                "deletions": 0,
                "lines": lines,
                "raw": content
            });
        }
    }

    json!({
        "success": true,
        "filePath": file_path,
        "additions": 0,
        "deletions": 0,
        "lines": [],
        "message": "No changes detected in this file."
    })
}

#[cfg(test)]
mod tests {
    use super::parse_unified_diff;

    #[test]
    fn parses_add_and_delete_lines() {
        let diff = "@@ -1,2 +1,2 @@\n-old\n+new\n same\n";
        let (additions, deletions, lines) = parse_unified_diff(diff);
        assert_eq!(additions, 1);
        assert_eq!(deletions, 1);
        assert_eq!(lines.len(), 4);
    }
}
