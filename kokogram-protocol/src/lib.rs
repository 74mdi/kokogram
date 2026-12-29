//! Wire types. WebSocket frames are MessagePack; REST bodies are JSON using the same structs.
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatKind {
    #[serde(rename = "self")]
    SelfChat,
    Dm,
    Group,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatInfo {
    pub id: i64,
    pub kind: ChatKind,
    /// The other user for a dm, your own username for the self chat, the group's name for a group.
    pub peer: String,
    pub pinned: bool,
    pub muted: bool,
    pub archived: bool,
    /// Groups only: who made the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    /// Groups only: every member, the owner and you included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<String>,
    /// When the newest message in this chat was written, on the server's clock. 0 means no message yet, and a client
    /// then keeps creation order inside its group. Additive: a client that does not know the field ignores it and shows
    /// what it showed before.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub last_activity: i64,
}

fn is_zero(v: &i64) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct State {
    pub username: String,
    pub chats: Vec<ChatInfo>,
}

/// One ciphertext copy, addressed to one device. `body` is base64 of the sealed payload.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OutEnvelope {
    pub device_id: i64,
    /// True while the sender's session with that device is still sending prekey frames.
    pub prekey: bool,
    pub body: String,
}

/// A stored envelope on its way to this device. Ack it by `id` once it is safely handled.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct InEnvelope {
    pub id: i64,
    pub chat_id: i64,
    pub sender: String,
    pub sender_device: i64,
    pub client_id: String,
    pub prekey: bool,
    pub body: String,
}

/// Client to server. `Hello` must be the first frame, with `version` equal to PROTOCOL_VERSION.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ClientMsg {
    Hello { token: String, version: u32 },
    Send { chat_id: i64, client_id: String, envelopes: Vec<OutEnvelope> },
    /// These mailbox envelopes were handled; the server deletes them.
    Ack { ids: Vec<i64> },
    Typing { chat_id: i64 },
    Ping,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ServerMsg {
    /// Sent after Hello. Unacked envelopes follow.
    Welcome { username: String },
    /// The most envelopes one Send may carry. The server sends it right after Welcome.
    Limits { max_envelopes: u32 },
    Envelope { envelope: InEnvelope },
    /// The server stored every envelope of `client_id`; `ids` are the mailbox ids.
    Ack { client_id: String, ids: Vec<i64> },
    /// A `Send` was refused; the client must drop it from its outbox instead of retrying.
    Rejected { client_id: String, code: String, message: String },
    Typing { chat_id: i64, username: String },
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
    fn state_reads_groups_and_plain_chats() {
        let json = r#"{"username":"a","chats":[
            {"id":1,"kind":"self","peer":"a","pinned":false,"muted":false,"archived":false},
            {"id":2,"kind":"group","peer":"crew","pinned":false,"muted":false,"archived":false,"owner":"a","members":["a","b"]}]}"#;
        let s: State = serde_json::from_str(json).unwrap();
        assert_eq!(s.chats[0].members, Vec::<String>::new());
        assert_eq!(s.chats[1].kind, ChatKind::Group);
        assert_eq!(s.chats[1].owner.as_deref(), Some("a"));
        assert_eq!(s.chats[1].members, ["a", "b"]);
        assert!(!serde_json::to_string(&s.chats[0]).unwrap().contains("members"));
    }

    #[test]
    fn roundtrip() {
        let m = ClientMsg::Send {
            chat_id: 1,
            client_id: "c".into(),
            envelopes: vec![OutEnvelope { device_id: 5, prekey: true, body: "e1".into() }],
        };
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
        assert_eq!(hex(&encode(&ClientMsg::Hello { token: "t".into(), version: 3 })), "81a548656c6c6f92a17403");
        assert_eq!(hex(&encode(&ClientMsg::Ping)), "a450696e67");
        let send = ClientMsg::Send {
            chat_id: 1,
            client_id: "c".into(),
            envelopes: vec![OutEnvelope { device_id: 5, prekey: false, body: "e1".into() }],
        };
        assert_eq!(hex(&encode(&send)), "81a453656e649301a163919305c2a26531");
        assert_eq!(hex(&encode(&ClientMsg::Ack { ids: vec![1, 2] })), "81a341636b91920102");
        assert_eq!(hex(&encode(&ServerMsg::Pong)), "a4506f6e67");
        assert_eq!(hex(&encode(&ServerMsg::Welcome { username: "a".into() })), "81a757656c636f6d6591a161");
        assert_eq!(hex(&encode(&ServerMsg::Typing { chat_id: 1, username: "a".into() })), "81a6547970696e679201a161");
        let env = ServerMsg::Envelope { envelope: InEnvelope {
            id: 3,
            chat_id: 1,
            sender: "a".into(),
            sender_device: 2,
            client_id: "c".into(),
            prekey: false,
            body: "x".into(),
        } };
        assert_eq!(hex(&encode(&env)), "81a8456e76656c6f706591970301a16102a163c2a178");
        assert_eq!(hex(&encode(&ServerMsg::Ack { client_id: "c".into(), ids: vec![7] })), "81a341636b92a1639107");
    }
}
