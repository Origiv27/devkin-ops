use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use serde_json::{json, Value};

const USER_AGENT_VALUE: &str = "DevKin-Ops-App";
const CLIENT_ID: &str = "178c6fc778ccc68e1d6a";

fn client() -> reqwest::Client {
    reqwest::Client::new()
}

fn github_headers(token: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static(USER_AGENT_VALUE));
    headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github+json"));
    if let Some(token) = token.map(str::trim).filter(|value| !value.is_empty()) {
        if let Ok(value) = HeaderValue::from_str(&format!("Bearer {token}")) {
            headers.insert(AUTHORIZATION, value);
        }
    }
    headers
}

pub async fn validate_token(token: &str) -> Value {
    if token.trim().is_empty() {
        return json!({ "success": false, "error": "Token cannot be empty." });
    }
    let clean = token.trim();
    let response = match client()
        .get("https://api.github.com/user")
        .headers(github_headers(Some(clean)))
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            return json!({
                "success": false,
                "error": format!("Connection error: {}", error)
            });
        }
    };

    match response.status().as_u16() {
        401 => {
            return json!({
                "success": false,
                "error": "Invalid GitHub Token (Bad credentials). Check if you copied the full token starting with ghp_ or github_pat_"
            });
        }
        403 => {
            return json!({
                "success": false,
                "error": "Token access forbidden or rate limit exceeded."
            });
        }
        status if !(200..300).contains(&status) => {
            return json!({
                "success": false,
                "error": format!("GitHub API error (Status {status}): {}", response.status().canonical_reason().unwrap_or("Unknown"))
            });
        }
        _ => {}
    }

    let user: Value = match response.json().await {
        Ok(user) => user,
        Err(error) => {
            return json!({ "success": false, "error": format!("Connection error: {error}") });
        }
    };

    let mut email = user.get("email").and_then(|value| value.as_str()).map(|value| value.to_string());
    if email.as_deref().unwrap_or("").is_empty() {
        if let Ok(email_response) = client()
            .get("https://api.github.com/user/emails")
            .headers(github_headers(Some(clean)))
            .send()
            .await
        {
            if email_response.status().is_success() {
                if let Ok(emails) = email_response.json::<Vec<Value>>().await {
                    let primary = emails
                        .iter()
                        .find(|item| item.get("primary").and_then(|value| value.as_bool()).unwrap_or(false))
                        .or_else(|| emails.first());
                    if let Some(primary) = primary {
                        email = primary
                            .get("email")
                            .and_then(|value| value.as_str())
                            .map(|value| value.to_string());
                    }
                }
            }
        }
    }

    let login = user.get("login").and_then(|value| value.as_str()).unwrap_or("");
    json!({
        "success": true,
        "user": {
            "username": login,
            "name": user.get("name").and_then(|value| value.as_str()).filter(|value| !value.is_empty()).unwrap_or(login),
            "email": email.filter(|value| !value.is_empty()).unwrap_or_else(|| format!("{login}@users.noreply.github.com")),
            "avatarUrl": user.get("avatar_url").cloned().unwrap_or(Value::Null),
            "htmlUrl": user.get("html_url").cloned().unwrap_or(Value::Null)
        }
    })
}

pub async fn create_repository(token: &str, repo_name: &str, description: &str, is_private: bool) -> Value {
    let response = match client()
        .post("https://api.github.com/user/repos")
        .headers(github_headers(Some(token)))
        .json(&json!({
            "name": repo_name,
            "description": description,
            "private": is_private,
            "auto_init": false
        }))
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => {
            return json!({ "success": false, "error": error.to_string() });
        }
    };

    let status = response.status();
    let body: Value = response.json().await.unwrap_or_else(|_| json!({}));
    if status.is_success() {
        return json!({
            "success": true,
            "repo": {
                "name": body.get("name").cloned().unwrap_or(Value::Null),
                "cloneUrlHttps": body.get("clone_url").cloned().unwrap_or(Value::Null),
                "cloneUrlSsh": body.get("ssh_url").cloned().unwrap_or(Value::Null),
                "htmlUrl": body.get("html_url").cloned().unwrap_or(Value::Null)
            }
        });
    }

    let mut error = body
        .get("message")
        .and_then(|value| value.as_str())
        .unwrap_or("Failed to create repository on GitHub")
        .to_string();
    if let Some(errors) = body.get("errors").and_then(|value| value.as_array()) {
        let details: Vec<String> = errors
            .iter()
            .filter_map(|item| item.get("message").and_then(|value| value.as_str()).map(|value| value.to_string()))
            .collect();
        if !details.is_empty() {
            error = format!("{error}: {}", details.join(", "));
        }
    }
    json!({ "success": false, "error": error })
}

pub async fn list_repositories(token: &str, per_page: u32, page: u32) -> Value {
    if token.trim().is_empty() {
        return json!({ "success": false, "error": "Token is required" });
    }
    let url = format!(
        "https://api.github.com/user/repos?per_page={per_page}&page={page}&sort=updated&affiliation=owner,collaborator"
    );
    let response = match client()
        .get(url)
        .headers(github_headers(Some(token.trim())))
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => return json!({ "success": false, "error": error.to_string() }),
    };

    if !response.status().is_success() {
        if response.status().as_u16() == 401 {
            return json!({ "success": false, "error": "Unauthorized: GitHub token has expired or is invalid." });
        }
        return json!({
            "success": false,
            "error": format!("GitHub API error ({}): {}", response.status().as_u16(), response.status().canonical_reason().unwrap_or("Unknown"))
        });
    }

    let data: Value = match response.json().await {
        Ok(data) => data,
        Err(_) => return json!({ "success": false, "error": "Unexpected response format from GitHub" }),
    };
    let Some(items) = data.as_array() else {
        return json!({ "success": false, "error": "Unexpected response format from GitHub" });
    };

    let repos: Vec<Value> = items
        .iter()
        .map(|repo| {
            json!({
                "id": repo.get("id").cloned().unwrap_or(json!(0)),
                "name": repo.get("name").cloned().unwrap_or(json!("")),
                "fullName": repo.get("full_name").cloned().unwrap_or(json!("")),
                "owner": repo.pointer("/owner/login").cloned().unwrap_or(json!("")),
                "isPrivate": repo.get("private").and_then(|value| value.as_bool()).unwrap_or(false),
                "htmlUrl": repo.get("html_url").cloned().unwrap_or(json!("")),
                "cloneUrlHttps": repo.get("clone_url").cloned().unwrap_or(json!("")),
                "cloneUrlSsh": repo.get("ssh_url").cloned().unwrap_or(json!("")),
                "description": repo.get("description").and_then(|value| value.as_str()).unwrap_or(""),
                "isFork": repo.get("fork").and_then(|value| value.as_bool()).unwrap_or(false),
                "language": repo.get("language").cloned().unwrap_or(Value::Null),
                "starsCount": repo.get("stargazers_count").cloned().unwrap_or(json!(0)),
                "forksCount": repo.get("forks_count").cloned().unwrap_or(json!(0)),
                "updatedAt": repo.get("updated_at").cloned().unwrap_or(json!("")),
                "defaultBranch": repo.get("default_branch").and_then(|value| value.as_str()).unwrap_or("main")
            })
        })
        .collect();

    json!({ "success": true, "repos": repos })
}

pub async fn delete_repository(token: &str, owner: &str, repo: &str) -> Value {
    if token.trim().is_empty() {
        return json!({ "success": false, "error": "Token is required" });
    }
    if owner.is_empty() || repo.is_empty() {
        return json!({ "success": false, "error": "Owner and repository name are required" });
    }

    let url = format!(
        "https://api.github.com/repos/{}/{}",
        urlencoding::encode(owner),
        urlencoding::encode(repo)
    );
    let response = match client()
        .delete(url)
        .headers(github_headers(Some(token.trim())))
        .send()
        .await
    {
        Ok(response) => response,
        Err(error) => return json!({ "success": false, "error": error.to_string() }),
    };

    match response.status().as_u16() {
        204 => json!({
            "success": true,
            "message": format!("Repository {owner}/{repo} was deleted permanently from GitHub.")
        }),
        403 => json!({
            "success": false,
            "error": "Permission denied: Your GitHub token is missing the \"delete_repo\" scope. Please edit your token on GitHub and enable \"delete_repo\" to allow deleting repositories."
        }),
        404 => json!({
            "success": false,
            "error": format!("Repository {owner}/{repo} was not found on GitHub (it may have already been deleted).")
        }),
        status => json!({
            "success": false,
            "error": format!("GitHub API error ({status}): {}", response.status().canonical_reason().unwrap_or("Unknown"))
        }),
    }
}

pub async fn check_repo_exists(token: &str, owner: &str, repo: &str) -> Value {
    if owner.is_empty() || repo.is_empty() {
        return json!({ "success": false, "error": "Owner and repo required" });
    }
    let url = format!(
        "https://api.github.com/repos/{}/{}",
        urlencoding::encode(owner),
        urlencoding::encode(repo)
    );
    let response = match client()
        .get(url)
        .headers(github_headers(if token.trim().is_empty() { None } else { Some(token) }))
        .send()
        .await
    {
        Ok(response) => response,
        Err(_) => return json!({ "success": false, "error": "Failed to probe repository" }),
    };

    match response.status().as_u16() {
        200 => {
            let data = response.json::<Value>().await.unwrap_or(Value::Null);
            json!({ "success": true, "exists": true, "repo": data })
        }
        404 => json!({ "success": true, "exists": false, "status": 404 }),
        403 => json!({ "success": false, "error": "Rate limit or forbidden", "status": 403 }),
        status => json!({ "success": false, "error": format!("GitHub API error ({status})"), "status": status }),
    }
}

pub async fn start_device_flow() -> Value {
    let response = match client()
        .post("https://github.com/login/device/code")
        .header(ACCEPT, "application/json")
        .header(USER_AGENT, USER_AGENT_VALUE)
        .json(&json!({ "client_id": CLIENT_ID, "scope": "repo user" }))
        .send()
        .await
    {
        Ok(response) => response,
        Err(_) => return json!({ "success": false, "error": "Network error" }),
    };

    let data: Value = response.json().await.unwrap_or_else(|_| json!({}));
    if data.get("device_code").and_then(|value| value.as_str()).is_some() {
        return json!({
            "success": true,
            "deviceCode": data.get("device_code").cloned().unwrap_or(Value::Null),
            "userCode": data.get("user_code").cloned().unwrap_or(Value::Null),
            "verificationUri": data.get("verification_uri").cloned().unwrap_or(json!("https://github.com/login/device")),
            "expiresIn": data.get("expires_in").cloned().unwrap_or(Value::Null),
            "interval": data.get("interval").cloned().unwrap_or(json!(5))
        });
    }

    json!({
        "success": false,
        "error": data.get("error_description").or_else(|| data.get("error")).cloned().unwrap_or(json!("Failed to start GitHub device flow"))
    })
}

pub async fn poll_device_token(device_code: &str) -> Value {
    let response = match client()
        .post("https://github.com/login/oauth/access_token")
        .header(ACCEPT, "application/json")
        .header(USER_AGENT, USER_AGENT_VALUE)
        .json(&json!({
            "client_id": CLIENT_ID,
            "device_code": device_code,
            "grant_type": "urn:ietf:params:oauth:grant-type:device_code"
        }))
        .send()
        .await
    {
        Ok(response) => response,
        Err(_) => return json!({ "success": false, "error": "Network error polling token" }),
    };

    let data: Value = response.json().await.unwrap_or_else(|_| json!({}));
    if let Some(token) = data.get("access_token").and_then(|value| value.as_str()) {
        return json!({ "success": true, "accessToken": token });
    }
    if data.get("error").and_then(|value| value.as_str()) == Some("authorization_pending") {
        return json!({ "success": false, "pending": true });
    }
    if data.get("error").and_then(|value| value.as_str()) == Some("slow_down") {
        return json!({
            "success": false,
            "pending": true,
            "slowDown": true,
            "nextInterval": data.get("interval").cloned().unwrap_or(json!(10))
        });
    }
    json!({
        "success": false,
        "error": data.get("error_description").or_else(|| data.get("error")).cloned().unwrap_or(json!("Authorization failed"))
    })
}
