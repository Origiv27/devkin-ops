use std::fs;
use std::path::Path;

use regex::Regex;
use serde_json::{json, Value};

use super::cli::{folder_exists, is_git_repo, run_git};
use super::types::SensitiveFileMatch;

struct Rule {
    regex: Regex,
    reason: &'static str,
    severity: &'static str,
    pattern: &'static str,
}

fn rules() -> Vec<Rule> {
    vec![
        Rule {
            regex: Regex::new(r"(?i)(^|/)\.env(\.[a-zA-Z0-9._-]+)*$").unwrap(),
            reason: "Environment & Secret Config",
            severity: "critical",
            pattern: ".env*",
        },
        Rule {
            regex: Regex::new(r"(?i)(^|/)(id_rsa|id_dsa|id_ed25519|id_ecdsa)(\.pub)?$").unwrap(),
            reason: "Private Key or Certificate",
            severity: "critical",
            pattern: "id_*",
        },
        Rule {
            regex: Regex::new(r"(?i)\.(pem|key|pfx|p12|pkcs12|keystore)$").unwrap(),
            reason: "Private Key or Certificate",
            severity: "critical",
            pattern: "*.pem",
        },
        Rule {
            regex: Regex::new(r"(?i)(credentials|client_secret|service[-_]account|serviceAccountKey|firebase[-_]adminsdk).*\.json$").unwrap(),
            reason: "Service Account or API Credentials",
            severity: "critical",
            pattern: "*credentials*.json",
        },
        Rule {
            regex: Regex::new(r"(?i)(^|/)\.aws/(credentials|config)").unwrap(),
            reason: "Service Account or API Credentials",
            severity: "critical",
            pattern: ".aws/",
        },
        Rule {
            regex: Regex::new(r"(?i)(^|/)token\.json$").unwrap(),
            reason: "Service Account or API Credentials",
            severity: "critical",
            pattern: "token.json",
        },
        Rule {
            regex: Regex::new(r"(?i)(^|/)node_modules/").unwrap(),
            reason: "Build Artifacts or Dependencies",
            severity: "warning",
            pattern: "node_modules/",
        },
        Rule {
            regex: Regex::new(r"(?i)(^|/)(venv|\.venv)/").unwrap(),
            reason: "Build Artifacts or Dependencies",
            severity: "warning",
            pattern: ".venv/",
        },
    ]
}

pub fn detect_sensitive_files(file_paths: &[String]) -> Vec<SensitiveFileMatch> {
    let compiled = rules();
    let mut matches = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for file_path in file_paths {
        let normalized = file_path.replace('\\', "/");
        for rule in &compiled {
            if rule.regex.is_match(&normalized) {
                if seen.insert(normalized.clone()) {
                    matches.push(SensitiveFileMatch {
                        path: normalized,
                        reason: rule.reason.to_string(),
                        severity: rule.severity.to_string(),
                        recommended_pattern: rule.pattern.to_string(),
                    });
                }
                break;
            }
        }
    }

    matches
}

pub fn add_to_gitignore(folder_path: &str, files_or_patterns: &[String]) -> Value {
    if folder_path.is_empty() || !folder_exists(folder_path) {
        return json!({ "success": false, "error": "Folder does not exist" });
    }

    let gitignore_path = Path::new(folder_path).join(".gitignore");
    let current_content = fs::read_to_string(&gitignore_path).unwrap_or_default();
    let lines: Vec<String> = current_content
        .split('\n')
        .map(|line| line.trim().to_string())
        .collect();
    let mut new_patterns = Vec::new();

    for item in files_or_patterns {
        let pattern = if item.starts_with(".env") {
            ".env*".to_string()
        } else {
            item.clone()
        };
        if !lines.iter().any(|line| line == &pattern) && !new_patterns.iter().any(|existing| existing == &pattern)
        {
            new_patterns.push(pattern);
        }
    }

    if !new_patterns.is_empty() {
        let mut updated = current_content;
        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated.push_str("\n# DevKin Ops Secret Shield\n");
        updated.push_str(&new_patterns.join("\n"));
        updated.push('\n');
        if let Err(error) = fs::write(&gitignore_path, updated) {
            return json!({ "success": false, "error": error.to_string() });
        }
    }

    if is_git_repo(folder_path) {
        for item in files_or_patterns {
            let _ = run_git(
                folder_path,
                &["rm", "--cached", "-r", "--ignore-unmatch", item],
            );
        }
    }

    json!({
        "success": true,
        "addedPatterns": new_patterns,
        "message": format!("Successfully protected {} file(s) in .gitignore", files_or_patterns.len())
    })
}

#[cfg(test)]
mod tests {
    use super::detect_sensitive_files;

    #[test]
    fn detects_env_and_keys() {
        let matches = detect_sensitive_files(&[
            ".env".into(),
            "src/id_rsa".into(),
            "README.md".into(),
            "config/credentials.json".into(),
        ]);
        let paths: Vec<_> = matches.iter().map(|item| item.path.as_str()).collect();
        assert!(paths.contains(&".env"));
        assert!(paths.contains(&"src/id_rsa"));
        assert!(paths.contains(&"config/credentials.json"));
        assert!(!paths.contains(&"README.md"));
    }
}
