/*
 * Copyright (c) 2026 Robert Bosch Manufacturing Solutions GmbH
 *
 * See the AUTHORS file(s) distributed with this work for
 * additional information regarding authorship.
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 *
 * SPDX-License-Identifier: MPL-2.0
 */

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::State;

use crate::backend::BackendState;

const KEYRING_SERVICE: &str = "esmf-aspect-model-editor";
const API_PATH: &str = "/ame/api/sources/github";
const BACKEND_TOKEN_HEADER: &str = "X-AME-Token";
const GITHUB_TOKEN_HEADER: &str = "X-AME-GitHub-Token";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const READ_TIMEOUT: Duration = Duration::from_secs(15 * 60);

#[derive(Default)]
pub struct GithubTokenState {
    session_tokens: Mutex<HashMap<String, String>>,
}

impl GithubTokenState {
    pub fn new() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GithubTokenInfo {
    pub stored: bool,
    pub persistent: bool,
}

fn account(host: &str) -> Result<String, String> {
    let host = host.trim().to_ascii_lowercase();
    let valid = !host.is_empty()
        && host.len() <= 253
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':');
    if valid {
        Ok(format!("github-token:{host}"))
    } else {
        Err(format!("Invalid GitHub host: {host}"))
    }
}

fn entry(host: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, &account(host)?).map_err(|error| error.to_string())
}

fn read_token(state: &GithubTokenState, host: &str) -> Option<String> {
    let key = account(host).ok()?;
    if let Some(token) = state.session_tokens.lock().unwrap().get(&key) {
        return Some(token.clone());
    }
    match entry(host).ok()?.get_password() {
        Ok(token) => Some(token),
        Err(keyring::Error::NoEntry) => None,
        Err(error) => {
            log::warn!("Could not read the GitHub token for {host}: {error}");
            None
        }
    }
}

#[tauri::command]
pub fn github_token_set(
    state: State<'_, GithubTokenState>,
    host: String,
    token: String,
) -> Result<GithubTokenInfo, String> {
    let key = account(&host)?;
    let token = token.trim().to_string();
    if token.is_empty() || token.chars().any(|c| c.is_control()) {
        return Err("The token is empty or contains invalid characters.".to_string());
    }
    match entry(&host).and_then(|entry| {
        entry
            .set_password(&token)
            .map_err(|error| error.to_string())
    }) {
        Ok(()) => {
            state.session_tokens.lock().unwrap().remove(&key);
            Ok(GithubTokenInfo {
                stored: true,
                persistent: true,
            })
        }
        Err(error) => {
            log::warn!("No credential store available, keeping the GitHub token for {host} until the app is closed: {error}");
            state.session_tokens.lock().unwrap().insert(key, token);
            Ok(GithubTokenInfo {
                stored: true,
                persistent: false,
            })
        }
    }
}

#[tauri::command]
pub fn github_token_delete(state: State<'_, GithubTokenState>, host: String) -> Result<(), String> {
    let key = account(&host)?;
    state.session_tokens.lock().unwrap().remove(&key);
    match entry(&host)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
pub fn github_token_info(
    state: State<'_, GithubTokenState>,
    host: String,
) -> Result<GithubTokenInfo, String> {
    let key = account(&host)?;
    if state.session_tokens.lock().unwrap().contains_key(&key) {
        return Ok(GithubTokenInfo {
            stored: true,
            persistent: false,
        });
    }
    Ok(GithubTokenInfo {
        stored: read_token(&state, &host).is_some(),
        persistent: true,
    })
}

#[tauri::command]
pub async fn github_source_action(
    backend_state: State<'_, BackendState>,
    token_state: State<'_, GithubTokenState>,
    id: String,
    host: String,
    action: String,
) -> Result<serde_json::Value, String> {
    if action != "check" && action != "sync" {
        return Err(format!("Unknown action: {action}"));
    }
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    {
        return Err(format!("Invalid source id: {id}"));
    }
    let status = backend_state.status();
    let port: u16 = status
        .port
        .parse()
        .map_err(|_| "The backend is not available.".to_string())?;
    let mut headers = Vec::new();
    if let Some(token) = status.token {
        headers.push((BACKEND_TOKEN_HEADER, token));
    }
    if let Some(token) = read_token(&token_state, &host) {
        headers.push((GITHUB_TOKEN_HEADER, token));
    }
    let path = format!("{API_PATH}/{id}/{action}");

    let response = post(port, &path, &headers).await?;
    let body: serde_json::Value =
        serde_json::from_slice(&response.body).unwrap_or(serde_json::Value::Null);
    if (200..300).contains(&response.status) {
        Ok(body)
    } else {
        let message = body
            .get("error")
            .and_then(|error| error.get("message"))
            .or_else(|| body.get("message"))
            .and_then(|message| message.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("The backend answered with HTTP {}.", response.status));
        Err(message)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Response {
    status: u16,
    body: Vec<u8>,
}

async fn post(port: u16, path: &str, headers: &[(&str, String)]) -> Result<Response, String> {
    let client = reqwest::Client::builder()
        .http2_prior_knowledge()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(READ_TIMEOUT)
        .no_proxy()
        .build()
        .map_err(|error| error.to_string())?;
    let mut request = client
        .post(format!("http://127.0.0.1:{port}{path}"))
        .header(reqwest::header::ACCEPT, "application/json");
    for (name, value) in headers {
        let value = reqwest::header::HeaderValue::from_str(value)
            .map_err(|_| format!("Invalid value for header {name}."))?;
        request = request.header(*name, value);
    }
    let response = request.send().await.map_err(|error| {
        if error.is_connect() {
            format!("The backend is not reachable: {error}")
        } else {
            error.to_string()
        }
    })?;
    let status = response.status().as_u16();
    let body = response
        .bytes()
        .await
        .map_err(|error| error.to_string())?
        .to_vec();
    Ok(Response { status, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_hosts() {
        assert_eq!("github-token:github.com", account(" GitHub.com ").unwrap());
        assert_eq!(
            "github-token:git.corp.example:8443",
            account("git.corp.example:8443").unwrap()
        );
        assert!(account("").is_err());
        assert!(account("evil host\n").is_err());
    }

    #[tokio::test]
    async fn rejects_header_injection() {
        let headers = [(GITHUB_TOKEN_HEADER, "abc\r\nX-Evil: 1".to_string())];
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(post(port, "/x", &headers)
            .await
            .unwrap_err()
            .contains("Invalid value"));
    }

    #[tokio::test]
    async fn uses_http2_only() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut preface = [0u8; 24];
            socket.read_exact(&mut preface).await.unwrap();
            preface
        });
        let _ = post(port, "/x", &[]).await;
        assert_eq!(b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n", &server.await.unwrap());
    }
}
