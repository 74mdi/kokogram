//! Wire types. WebSocket frames are MessagePack; REST bodies are JSON using the same structs.
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub id: i64,
    pub chat_id: i64,
    pub author: String,
    pub client_id: String,
    pub content: String,
    pub reply_to: Option<i64>,
    pub created: i64,
    pub edited: Option<i64>,
    pub deleted: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatKind {
    #[serde(rename = "self")]
    SelfChat,
    Dm,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatInfo {
    pub id: i64,
    pub kind: ChatKind,
    /// The other user for a dm, your own username for the self chat.
    pub peer: String,
    pub unread: i64,
    pub last_id: i64,
    pub pinned: bool,
    pub muted: bool,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub username: String,
    pub chats: Vec<ChatInfo>,
}

/// Client to server. `Hello` must be the first frame, with `version` equal to PROTOCOL_VERSION.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ClientMsg {
    Hello { token: String, last_seen: i64, version: u32 },
    Send { chat_id: i64, client_id: String, content: String, reply_to: Option<i64> },
    Edit { id: i64, content: String },
    Delete { id: i64 },
    Typing { chat_id: i64 },
    Read { chat_id: i64, message_id: i64 },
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
    Deleted { id: i64, chat_id: i64 },
    Typing { chat_id: i64, username: String },
    /// A `Send` was refused; the client must drop it from its outbox instead of retrying.
    Rejected { client_id: String, code: String, message: String },
    /// `chat_id` was read up to `message_id`, by this user on another device or by the peer.
    ReadUpTo { chat_id: i64, message_id: i64 },
    /// `username` opened its first socket or closed its last one. Sent to people who share a chat with them,
    /// and once per user already online right after Welcome.
    Presence { username: String, online: bool },
    /// Chats, settings or blocks changed; refetch /api/state.
    StateChanged,
    Pong,
    Error { code: String, message: String },
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
    /// Optional device name shown under linked devices.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenReply {
    pub token: String,
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DeviceInfo {
    pub id: i64,
    pub name: String,
    pub created: i64,
    pub last_active: i64,
    pub current: bool,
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
        let m = ClientMsg::Send { chat_id: 1, client_id: "c".into(), content: "hi".into(), reply_to: None };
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
    /// unit variants are the name as a string, structs are arrays. The Bun server's vectors match these.
    #[test]
    fn golden_frames() {
        assert_eq!(hex(&encode(&ClientMsg::Hello { token: "t".into(), last_seen: 5, version: 2 })), "81a548656c6c6f93a1740502");
        assert_eq!(hex(&encode(&ClientMsg::Ping)), "a450696e67");
        let send = ClientMsg::Send { chat_id: 1, client_id: "c".into(), content: "hi".into(), reply_to: None };
        assert_eq!(hex(&encode(&send)), "81a453656e649401a163a26869c0");
        assert_eq!(hex(&encode(&ServerMsg::Pong)), "a4506f6e67");
        assert_eq!(hex(&encode(&ServerMsg::Welcome { username: "a".into(), gap: false })), "81a757656c636f6d6592a161c2");
        assert_eq!(hex(&encode(&ServerMsg::Typing { chat_id: 1, username: "a".into() })), "81a6547970696e679201a161");
    }
}
