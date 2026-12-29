//! Blocking REST calls. The core runs them on tokio's blocking pool.
use crate::CoreError;
use kokogram_crypto::PublicBundle;
use kokogram_protocol::{State, TokenReply};
use serde::de::DeserializeOwned;
use serde::Deserialize;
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
        // Asked to slow down: not the item's fault, so callers retry instead of failing it.
        ureq::Error::Status(429, _) => CoreError::Network("the server asked to slow down".into()),
        ureq::Error::Status(_, r) => CoreError::Server(r.into_json::<serde_json::Value>().ok().and_then(|v| v["error"].as_str().map(String::from)).unwrap_or_else(|| "request failed".into())),
        // A mistyped server address is the person's own typing, not a broken server, so it is said in words they can act
        // on instead of the URL library's parse error, which named a variant and no field.
        ureq::Error::Transport(t) if t.kind() == ureq::ErrorKind::InvalidUrl => CoreError::Network(
            "the address needs http:// or https:// and a port, like http://127.0.0.1:8080".into(),
        ),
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

pub fn delete(server: &str, token: &str, path: &str) -> Result<serde_json::Value, CoreError> {
    json(agent().delete(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).call().map_err(map_err)?)
}

pub fn get_json(server: &str, token: &str, path: &str) -> Result<serde_json::Value, CoreError> {
    get(server, token, path)
}

fn get<T: DeserializeOwned>(server: &str, token: &str, path: &str) -> Result<T, CoreError> {
    json(agent().get(&format!("{}{path}", http_base(server))).set("Authorization", &format!("Bearer {token}")).call().map_err(map_err)?)
}

pub fn auth(server: &str, register: bool, username: &str, password: &str, device: Option<&str>, recovery: Option<&str>) -> Result<TokenReply, CoreError> {
    let mut body = serde_json::json!({ "username": username, "password": password });
    if let Some(d) = device {
        body["device"] = d.into();
    }
    if let Some(r) = recovery {
        body["recovery"] = r.into();
    }
    let v = post(server, None, if register { "/api/register" } else { "/api/login" }, &body)?;
    serde_json::from_value(v).map_err(|e| CoreError::Internal(e.to_string()))
}

/// Signs in with a recovery verifier and sets a new password. The server signs every other device out.
pub fn recover(server: &str, username: &str, verifier: &str, password: &str, device: Option<&str>) -> Result<TokenReply, CoreError> {
    let mut body = serde_json::json!({ "username": username, "recovery": verifier, "password": password });
    if let Some(d) = device {
        body["device"] = d.into();
    }
    serde_json::from_value(post(server, None, "/api/recover", &body)?).map_err(|e| CoreError::Internal(e.to_string()))
}

pub fn state(server: &str, token: &str) -> Result<State, CoreError> {
    get(server, token, "/api/state")
}

/// One device of a user as the server lists it, without claiming any of its keys.
#[derive(Debug, Deserialize)]
pub struct DeviceKey {
    pub device_id: i64,
    pub identity_key: String,
}

pub fn device_keys(server: &str, token: &str, name: &str) -> Result<Vec<DeviceKey>, CoreError> {
    let v: serde_json::Value = get(server, token, &format!("/api/keys/{name}/devices"))?;
    serde_json::from_value(v["devices"].clone()).map_err(|e| CoreError::Internal(e.to_string()))
}

/// One device's bundle. The server hands out a one-time prekey with it, once.
pub fn bundle(server: &str, token: &str, name: &str, device: i64) -> Result<PublicBundle, CoreError> {
    let v: serde_json::Value = get(server, token, &format!("/api/keys/{name}?device={device}"))?;
    let first = v["devices"].get(0).cloned().ok_or_else(|| CoreError::Server("that device has no keys".into()))?;
    serde_json::from_value(first).map_err(|e| CoreError::Internal(e.to_string()))
}

/// The server's id for the device behind `token`.
pub fn current_device(server: &str, token: &str) -> Result<i64, CoreError> {
    let v: serde_json::Value = get(server, token, "/api/devices")?;
    v.as_array().and_then(|a| a.iter().find(|d| d["current"].as_bool() == Some(true))).and_then(|d| d["id"].as_i64()).ok_or_else(|| CoreError::Internal("no current device".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_mistyped_server_address_is_said_in_words() {
        // The address the desktop was handed when a port was half typed. The URL library's own words named a variant and
        // pointed at no field, and that is what a person read on the login screen.
        let e = post("http://127.0.0.1:808http://127.0.0.1:18099", None, "/healthz", &serde_json::json!({}));
        let m = match e {
            Err(crate::CoreError::Network(m)) => m,
            other => panic!("expected a network error, got {other:?}"),
        };
        assert!(m.starts_with("the address needs"), "said: {m}");
        assert!(!m.contains("InvalidPort"), "still the library's words: {m}");
    }

    fn urls() {
        assert_eq!(ws_url("http://localhost:8080/"), "ws://localhost:8080/ws");
        assert_eq!(ws_url("https://chat.example.com"), "wss://chat.example.com/ws");
        assert_eq!(ws_url("chat.example.com"), "wss://chat.example.com/ws", "bare hosts default to TLS");
        assert_eq!(http_base(" http://10.0.0.2:8080/ "), "http://10.0.0.2:8080");
    }
}
