//! Wire types. WebSocket frames are MessagePack; REST bodies are JSON using the same structs.
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: i64,
    pub channel_id: i64,
    pub author: String,
    pub client_id: String,
    pub content: String,
    pub reply_to: Option<i64>,
    pub created: i64,
    pub edited: Option<i64>,
    pub deleted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Role {
    Owner,
    Admin,
    Member,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChannelInfo {
    pub id: i64,
    pub server_id: Option<i64>,
    pub name: String,
    pub unread: i64,
    pub last_id: i64,
    /// Category this server channel sits under, if any.
    #[serde(default)]
    pub category: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CategoryInfo {
    pub id: i64,
    pub name: String,
}

/// A server's custom rail icon. Set by admins, stored on the server, so every member sees the same one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServerIcon {
    /// One character.
    pub letter: String,
    /// One of ICON_FONTS.
    pub font: String,
    /// `#rrggbb`
    pub fg: String,
    /// `#rrggbb`
    pub bg: String,
}

pub const ICON_FONTS: [&str; 4] = ["sans", "serif", "mono", "cursive"];

impl ServerIcon {
    pub fn validate(&self) -> Result<(), String> {
        let hex = |s: &str| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit());
        if self.letter.chars().count() != 1 || self.letter.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return Err("icon letter must be one visible character".into());
        }
        if !ICON_FONTS.contains(&self.font.as_str()) {
            return Err("unknown icon font".into());
        }
        if !hex(&self.fg) || !hex(&self.bg) {
            return Err("icon colors must look like #rrggbb".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ServerInfo {
    pub id: i64,
    pub name: String,
    pub role: Role,
    pub channels: Vec<ChannelInfo>,
    pub members: Vec<(String, Role)>,
    pub icon: Option<ServerIcon>,
    #[serde(default)]
    pub categories: Vec<CategoryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub username: String,
    pub servers: Vec<ServerInfo>,
    pub dms: Vec<ChannelInfo>,
}

/// Client to server. `Hello` must be the first frame.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ClientMsg {
    Hello { token: String, last_seen: i64 },
    Send { channel_id: i64, client_id: String, content: String, reply_to: Option<i64> },
    Edit { id: i64, content: String },
    Delete { id: i64 },
    Typing { channel_id: i64 },
    Read { channel_id: i64, message_id: i64 },
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ServerMsg {
    /// Sent after Hello. `gap` is true when more than the resume limit was missed; refetch history.
    Welcome { username: String, gap: bool },
    /// Server stored the message; `message.id` is the server id for `client_id`.
    Ack { message: Message },
    New { message: Message },
    Edited { message: Message },
    Deleted { id: i64, channel_id: i64 },
    Typing { channel_id: i64, username: String },
    /// A `Send` was refused; the client must drop it from its outbox instead of retrying.
    Rejected { client_id: String, code: String, message: String },
    /// This user read `channel_id` up to `message_id` on another device.
    ReadUpTo { channel_id: i64, message_id: i64 },
    /// `username` opened its first socket or closed its last one. Sent to people who share a server or a DM with them,
    /// and once per user already online right after Welcome.
    Presence { username: String, online: bool },
    /// Servers, channels, members or roles changed; refetch /api/state.
    StateChanged,
    Pong,
    Error { code: String, message: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenReply {
    pub token: String,
    pub username: String,
}

pub fn encode<T: Serialize>(v: &T) -> Vec<u8> {
    rmp_serde::to_vec(v).expect("serialize")
}

pub fn decode<'a, T: Deserialize<'a>>(b: &'a [u8]) -> Result<T, rmp_serde::decode::Error> {
    rmp_serde::from_slice(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let m = ClientMsg::Send { channel_id: 1, client_id: "c".into(), content: "hi".into(), reply_to: None };
        let b = encode(&m);
        assert_eq!(decode::<ClientMsg>(&b).unwrap(), m);
    }
    #[test]
    fn garbage_rejected() {
        assert!(decode::<ClientMsg>(&[0xc1, 0xff, 0x00]).is_err());
    }

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }
    /// The documented wire shape (docs/api): enum variants with fields are `{Name: [fields in order]}`,
    /// unit variants are the name as a string, structs are arrays. The web client's vectors match these.
    #[test]
    fn golden_frames() {
        assert_eq!(hex(&encode(&ClientMsg::Hello { token: "t".into(), last_seen: 5 })), "81a548656c6c6f92a17405");
        assert_eq!(hex(&encode(&ClientMsg::Ping)), "a450696e67");
        let send = ClientMsg::Send { channel_id: 1, client_id: "c".into(), content: "hi".into(), reply_to: None };
        assert_eq!(hex(&encode(&send)), "81a453656e649401a163a26869c0");
        assert_eq!(hex(&encode(&ServerMsg::Pong)), "a4506f6e67");
        assert_eq!(hex(&encode(&ServerMsg::Welcome { username: "a".into(), gap: false })), "81a757656c636f6d6592a161c2");
        assert_eq!(hex(&encode(&ServerMsg::Typing { channel_id: 1, username: "a".into() })), "81a6547970696e679201a161");
    }
}
