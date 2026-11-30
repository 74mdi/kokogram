//! Kokogram client core: everything a client does except draw pixels.
//! Protocol, REST + WebSocket, auth, end-to-end encryption, reconnect and mailbox delivery, outbox,
//! SQLite message store with FTS5, unread and mention logic, and notification decisions. UIs call it and listen to `Event`s.
mod cache;
mod core;
mod e2e;
mod prepare;
pub mod markdown;
pub mod update;
mod rest;

pub use crate::core::{mentions, Core, CoreError, Event, EventStream, Recv, SessionInfo};
pub use cache::{Message, OutboxItem, Picture};
pub use kokogram_protocol::{ChatInfo, ChatKind, DeviceInfo, State};
