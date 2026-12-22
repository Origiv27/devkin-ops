use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitAccount {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub auth_type: Option<String>,
    #[serde(default)]
    pub pat_token: Option<String>,
    #[serde(default)]
    pub ssh_key_path: Option<String>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishOptions {
    pub folder_path: String,
    pub account: GitAccount,
    #[serde(default)]
    pub commit_message: Option<String>,
    #[serde(default)]
    pub branch_name: Option<String>,
    #[serde(default)]
    pub create_new_remote: Option<bool>,
    #[serde(default)]
    pub remote_repo_name: Option<String>,
    #[serde(default)]
    pub is_private: Option<bool>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub bypass_secret_shield: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SensitiveFileMatch {
    pub path: String,
    pub reason: String,
    pub severity: String,
    pub recommended_pattern: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    #[serde(rename = "type")]
    pub line_type: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub old_line_number: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_line_number: Option<u32>,
}

pub fn redact_token(message: &str, token: Option<&str>) -> String {
    let Some(raw) = token.map(str::trim).filter(|value| !value.is_empty()) else {
        return message.to_string();
    };
    let encoded = urlencoding::encode(raw);
    message.replace(raw, "***").replace(encoded.as_ref(), "***")
}
