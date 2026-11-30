//! Blocking REST calls. The core runs them on tokio's blocking pool.
use crate::CoreError;
use kokogram_protocol::{Message, State, TokenReply};
use serde::de::DeserializeOwned;
use std::time::Duration;

pub fn http_base(server: &str) -> String {
    let s = server.trim().trim_end_matches('/');
    if s.starts_with("http://") || s.starts_with("https://") { s.to_string() } else { format!("https://{s}") }
}

pub fn ws_url(server: &str) -> String {
    let b = http_base(server);
    match b.strip_prefix("https://") {
        Some(r) => format!("wss://{r}/ws"),
        None => format!("ws://{}/ws", b.strip_prefix("http://").unwrap_or(&b)),
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build()
}

fn map_err(e: ureq::Error) -> CoreError {
    match e {
        ureq::Error::Status(401, r) => {
            let m = r.into_json::<serde_json::Value>().ok().and_then(|v| v["error"].as_str().map(String::from));
            CoreError::Auth(m.unwrap_or_else(|| "not signed in".into()))
        }
        ureq::Error::Status(_, r) => CoreError::Server(r.into_json::<serde_json::Value>().ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_else(|| "request failed".into())),
        ureq::Error::Transport(t) => CoreError::Network(t.to_string()),
    }
}

fn json<T: DeserializeOwned>(r: ureq::Response) -> Result<T, CoreError> {
    r.into_json().map_err(|e| CoreError::Internal(e.to_string()))
}

pub fn post(server: &str, token: Option<&str>, path: &str, body: &serde_json::Value) -> Result<serde_json::Value, CoreError> {
    let mut r = agent().post(&format!("{}{path}", http_base(server)));
    if let Some(t) = token {
        r = r.set("Authorization", &format!("Bearer {t}"));
    }
    json(r.send_json(body).map_err(map_err)?)
}

pub fn put(server: &str, token: &str, path: &str, body: &serde_json::Value) -> Result<serde_json::Value, CoreError> {
    json(agent().put(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).send_json(body).map_err(map_err)?)
}

pub fn get_json(server: &str, token: &str, path: &str) -> Result<serde_json::Value, CoreError> {
    get(server, token, path)
}

pub fn delete(server: &str, token: &str, path: &str) -> Result<(), CoreError> {
    agent().delete(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).call().map_err(map_err)?;
    Ok(())
}

fn get<T: DeserializeOwned>(server: &str, token: &str, path: &str) -> Result<T, CoreError> {
    json(agent().get(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).call().map_err(map_err)?)
}

pub fn auth(server: &str, register: bool, username: &str, password: &str, device: Option<&str>) -> Result<TokenReply, CoreError> {
    let mut body = serde_json::json!({ "username": username, "password": password });
    if let Some(d) = device {
        body["device"] = d.into();
    }
    let v = post(server, None, if register { "/api/register" } else { "/api/login" }, &body)?;
    serde_json::from_value(v).map_err(|e| CoreError::Internal(e.to_string()))
}

pub fn state(server: &str, token: &str) -> Result<State, CoreError> {
    get(server, token, "/api/state")
}

pub fn history(server: &str, token: &str, chat: i64, before: Option<i64>, limit: usize) -> Result<Vec<Message>, CoreError> {
    let q = before.map(|b| format!("&before={b}")).unwrap_or_default();
    get(server, token, &format!("/api/chats/{chat}/messages?limit={limit}{q}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls() {
        assert_eq!(ws_url("http://localhost:8080/"), "ws://localhost:8080/ws");
        assert_eq!(ws_url("https://chat.example.com"), "wss://chat.example.com/ws");
        assert_eq!(ws_url("chat.example.com"), "wss://chat.example.com/ws", "bare hosts default to TLS");
        assert_eq!(http_base(" http://10.0.0.2:8080/ "), "http://10.0.0.2:8080");
    }
}
