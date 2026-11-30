# API

The REST API speaks JSON. Realtime is one WebSocket that speaks MessagePack. Both are served by the Kokogram server. Native clients, the web client and your own tools use the same calls.

There are no servers, channels or invites. A chat is a note to yourself or a direct message with one other person. That is the whole model.

## Authentication

`POST /api/register` and `POST /api/login` take `{"username", "password"}` and an optional `{"device"}` name shown under linked devices. They return `{"token", "username"}` with the username in lower case. Send the token on every other call as `Authorization: Bearer <token>`. `POST /api/logout` revokes it.

Errors are `{"error": "message"}` with a status code: 400 invalid input, 401 not signed in or wrong credentials, 403 not allowed, 404 not found, 409 conflict (for example a username that is taken), 422 a body with the wrong JSON shape or a field of the wrong type, 429 slow down.

## REST

| Call | Body | Reply |
| --- | --- | --- |
| `GET /healthz` | | `ok` |
| `GET /api/state` | | `{"username", "chats": [...]}` your chats, each with id, kind (`"self"` or `"dm"`), peer, unread count, last message id and your pinned, muted and archived flags |
| `POST /api/chats` | `{"username"}` | `{"chat_id"}` opens the dm with that user, or returns the one you already have |
| `GET /api/chats/{id}/messages?before={id}&limit={n}` | | Up to 100 messages (default 50), oldest first |
| `POST /api/chats/{id}/settings` | any of `{"pinned", "muted", "archived"}` booleans | `{}` sets your own flags on that chat |
| `GET /api/users?q={prefix}` | | Up to 8 usernames starting with the prefix, case-insensitive, literal match with no wildcards |
| `POST /api/users/{name}/block` | | `{}` |
| `POST /api/users/{name}/unblock` | | `{}` |
| `GET /api/blocks` | | The usernames you blocked |
| `POST /api/account/password` | `{"current", "next"}` | `{}` |
| `GET /api/devices` | | Your sessions as devices: id, name, created and last-active times, and which one is you |
| `POST /api/devices/revoke` | `{"id"}` | `{}` signs that device out |
| `POST /api/devices/revoke-others` | | `{"revoked": n}` signs out every device but this one |
| `DELETE /api/account` | `{"username"}` typed to confirm | `{}` deletes the account for good |
| `GET /api/settings` | | `{"presence", "read_receipts", "typing"}` booleans, synced across your devices |
| `PUT /api/settings` | all three booleans | `{}` |
| `GET /api/appearance` | | `{"appearance": {"theme", "shape", "accent", "updated"}}` or null |
| `PUT /api/appearance` | `{"theme", "shape"}` and optional `"accent"` | `{"appearance": {...}}` |
| `POST /api/push` | `{"kind": "unifiedpush" or "webpush", "endpoint", "p256dh", "auth"}` | `{}` stores a push endpoint (`p256dh` and `auth` only for webpush). Up to 10 per user |
| `POST /api/push/remove` | `{"endpoint"}` | `{}` |

A blocked user can no longer open a dm with you, and you see them under your blocked list. Turning presence off hides your online state from everyone else; it never hides theirs from you.

## Push notifications

A send fires only for users with no live socket; online users get the message over the WebSocket and nothing else. The payload is the smallest possible, `{"chat": <id>, "message": <id>}`: never message text, never a sender name.

- `unifiedpush`: a plain POST of that JSON to the endpoint. The distributor (ntfy, a Nextcloud server, and so on) sees the two ids.
- `webpush`: stored and accepted so web clients keep working, but payload encryption and VAPID are not implemented in the Bun server, so nothing is sent.

An endpoint that answers 404 or 410 is deleted. Pushes to one user are capped at a short burst per minute.

## WebSocket

Connect to `/ws`. Every frame is a binary MessagePack message. The first frame you send must be `Hello`, within 10 seconds, or the server closes the connection. The protocol version is 2; a `Hello` with any other version gets an `Error` with code `update` and the connection closes.

### Encoding

MessagePack in its compact form:

- A unit variant is its name as a string: `"Ping"`, `"Pong"`.
- A variant with fields is a map with one key, the variant name, and an array of the fields in the order listed below: `{"Hello": ["token", 5, 2]}`.
- A struct (a message) is an array of its fields in the order listed below.
- An absent optional value is nil.

The test `golden_frames` in `kokogram-protocol` pins exact bytes, and the server's own msgpack tests pin the same frames from the other side. For example `Ping` is `a4 50 69 6e 67`.

### Client to server

| Frame | Fields |
| --- | --- |
| `Hello` | `token`, `last_seen` (highest message id you have, or 0), `version` (2) |
| `Send` | `chat_id`, `client_id`, `content`, `reply_to` |
| `Edit` | `id`, `content` |
| `Delete` | `id` |
| `Typing` | `chat_id` |
| `Read` | `chat_id`, `message_id` |
| `Ping` | |

`client_id` is a string you choose and keep for the life of the message. Sending the same `client_id` again returns the same message and does not post a second one. Use a fresh random id per message and reuse it when you retry.

### Server to client

| Frame | Fields |
| --- | --- |
| `Welcome` | `username`, `gap`. When `gap` is true you missed more than the resume limit of 500: refetch history instead of expecting the missed messages. |
| `Ack` | `message`. Your `Send` was stored. `message.id` is the server id. |
| `New` | `message`. Delivered to both sides of the chat, and to your other connections. |
| `Edited` | `message` |
| `Deleted` | `id`, `chat_id` |
| `Typing` | `chat_id`, `username`. Only sent to users who keep typing indicators on. |
| `Rejected` | `client_id`, `code`, `message`. Drop that message from your outbox, do not retry. |
| `ReadUpTo` | `chat_id`, `message_id`. You read this chat on another device. |
| `Presence` | `username`, `online`. Only for users who keep presence on. |
| `StateChanged` | Refetch `/api/state`. |
| `Pong` | |
| `Error` | `code`, `message` |

### Message

On the WebSocket an array of: `id`, `chat_id`, `author`, `client_id`, `content`, `reply_to`, `created`, `edited`, `deleted`. Times are Unix milliseconds. A deleted message has `deleted` true.

### Resume

After a reconnect, send `Hello` with the highest message id you hold. The server sends every message you missed, in order, as `New` frames, right after `Welcome`. Deduplicate by id, because a message can arrive both live and in the resume.

### Keep alive

The server pings on its own schedule and closes a connection that has been silent for 70 seconds. Browsers answer protocol pings on their own. Send `Ping` yourself to check that the path is alive.
