# API

The REST API speaks JSON. Realtime is one WebSocket that speaks MessagePack. Both are served by the Kokogram server. Native clients, the web client and your own tools use the same calls.

There are no servers, channels or invites. A chat is a note to yourself or a direct message with one other person. That is the whole model.

The server is a blind mailbox. Clients encrypt everything end to end and send one opaque ciphertext envelope per recipient device. The server stores each envelope until that device acknowledges it, then deletes it; undelivered mail expires after 30 days. Text, images, replies, edits, deletes and read state all live inside the envelope. The server sees sender, recipient device, size and time, nothing else.

## Authentication

`POST /api/register` and `POST /api/login` take `{"username", "password"}` and an optional `{"device"}` name shown under linked devices. They return `{"token", "username"}` with the username in lower case. Send the token on every other call as `Authorization: Bearer <token>`. `POST /api/logout` revokes it.

Registration also takes an optional `{"recovery"}`: 64 hex characters, the SHA-256 verifier of the account's recovery phrase (the phrase itself never leaves the device). `POST /api/recover` takes `{"username", "recovery", "password", "device"}`, sets the new password, signs every other device out and returns a token like login. `GET /api/account/recovery` returns `{"set"}`. `PUT /api/account/recovery` takes `{"password", "recovery"}` and replaces the verifier.

Errors are `{"error": "message"}` with a status code: 400 invalid input, 401 not signed in or wrong credentials, 403 not allowed, 404 not found, 409 conflict (for example a username that is taken), 422 a body with the wrong JSON shape or a field of the wrong type, 429 slow down.

## REST

| Call | Body | Reply |
| --- | --- | --- |
| `GET /healthz` | | `ok` |
| `GET /api/state` | | `{"username", "chats": [...]}` your chats, each with id, kind (`"self"`, `"dm"` or `"group"`), peer (the group name for a group) and your pinned, muted and archived flags. A group also has `owner` and `members`. Unread counts are computed on the device; the server cannot see them |
| `POST /api/chats` | `{"username"}` | `{"chat_id"}` opens the dm with that user, or returns the one you already have |
| `POST /api/groups` | `{"name", "members": [usernames]}` | `{"chat_id"}` makes a group you own. The name is 1 to 40 characters, the group at most 8 people with you |
| `POST /api/groups/{id}/members` | `{"username"}` | `{}` owner only, adds a member |
| `DELETE /api/groups/{id}/members/{username}` | | `{}` owner removes a member, or a member removes themselves. The owner cannot leave |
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
| `GET /api/push/vapid` | none | `{"key"}` the server public key for Web Push |
| `POST /api/push/remove` | `{"endpoint"}` | `{}` |
| `PUT /api/keys/bundle` | `{"identity_key", "signing_key", "signed_prekey": {"id", "key", "signature"}, "one_time_prekeys": [{"id", "key"}]}` | `{}` stores this device's key bundle, replacing older keys. Keys are base64; identity and prekeys are 32 bytes, the signature 64. At most 100 one-time prekeys per call |
| `POST /api/keys/otks` | `{"one_time_prekeys": [{"id", "key"}]}` | `{}` adds more one-time prekeys, up to 200 stored per device |
| `GET /api/keys/count` | | `{"count"}` of your one-time prekeys still on the server, for replenishment |
| `GET /api/keys/{name}` | | `{"devices": [...]}` one bundle per device of that user. Each fetch claims and deletes one one-time prekey per device (`?device=<id>` limits it to one device), so a key is never handed out twice. When they run out, `one_time_prekey` is null and peers fall back to the signed prekey |
| `GET /api/keys/{name}/devices` | | `{"devices": [{device_id, device, identity_key, signing_key}]}` who holds which identity, claiming nothing. Use it to spot new devices and changed keys |

A blocked user can no longer open a dm with you, and you see them under your blocked list. Turning presence off hides your online state from everyone else; it never hides theirs from you.

## Push notifications

A send fires only for devices with no live socket; online devices get the envelope over the WebSocket and nothing else. The payload is a bare nudge, `{"chat": <id>}`: never message text, never a sender name, never a message id.

- `unifiedpush`: a plain POST of that JSON to the endpoint. The distributor (ntfy, a Nextcloud server, and so on) sees the two ids.
- `webpush`: the same bytes, encrypted for the browser (RFC 8291, `aes128gcm`) and signed with the server's VAPID key (RFC 8292). Get the public key from `GET /api/push/vapid` as `{"key"}`, base64url, to pass to `pushManager.subscribe`. The key is made on first use and stored in the database.

An endpoint that answers 404 or 410 is deleted. Pushes to one user are capped at a short burst per minute.

## WebSocket

Connect to `/ws`. Every frame is a binary MessagePack message. The first frame you send must be `Hello`, within 10 seconds, or the server closes the connection. The protocol version is 3; a `Hello` with any other version gets an `Error` with code `update` and the connection closes.

### Encoding

MessagePack in its compact form:

- A unit variant is its name as a string: `"Ping"`, `"Pong"`.
- A variant with fields is a map with one key, the variant name, and an array of the fields in the order listed below: `{"Hello": ["token", 3]}`.
- An envelope is an array of its fields in the order listed below.
- An absent optional value is nil.

The unit tests on both sides pin exact bytes (golden frames), for example `Ping` is `a4 50 69 6e 67`.

### Client to server

| Frame | Fields |
| --- | --- |
| `Hello` | `token`, `version` (3) |
| `Send` | `chat_id`, `client_id`, `envelopes`: one `[device_id, prekey, body]` per target device |
| `Ack` | `ids`: mailbox ids your device has stored |
| `Typing` | `chat_id` |
| `Ping` | |

`client_id` is a string you choose and keep for the life of the message. Sending the same `client_id` with the same device set returns the same mailbox ids and stores nothing twice; with a different set it is rejected as a conflict. Use a fresh random id per message and reuse it when you retry.

An envelope body is base64 ciphertext of at most 1.7 MB, so an image fits inside the encryption. One `Send` addresses at most 20 devices, and its envelopes together may hold at most 6 MB (the picture is sealed once per device). Every device in one `Send` must belong to a member of the chat. Sends are rate limited by bytes as well as by count.

### Server to client

| Frame | Fields |
| --- | --- |
| `Welcome` | `username` |
| `Envelope` | `[id, chat_id, sender, sender_device, client_id, prekey, body]`. A live delivery or, right after `Hello`, everything the mailbox held for your device. |
| `Ack` | `client_id`, `ids`. Your `Send` was stored; the mailbox ids are in envelope order. |
| `Rejected` | `client_id`, `code`, `message`. Drop that message from your outbox, do not retry. |
| `Typing` | `chat_id`, `username`. Only sent to users who keep typing indicators on. |
| `Presence` | `username`, `online`. Only for users who keep presence on. |
| `StateChanged` | Refetch `/api/state`. |
| `Pong` | |
| `Error` | `code`, `message` |

### Delivery and acks

After `Hello` and `Welcome` the server sends every envelope waiting for your device, oldest first. Live sends arrive the same way. Once you have decrypted and stored an envelope locally, send `Ack` with its id and the server forgets it. Without an ack the same envelope comes back on your next connection. A device can only ack its own mail.
### Keep alive

The server pings on its own schedule and closes a connection that has been silent for 70 seconds. Browsers answer protocol pings on their own. Send `Ping` yourself to check that the path is alive.
