# Kokogram

A private messenger. 1:1 chats and a note to self, end-to-end encrypted,
with username and password accounts. Small groups are planned.

Kokogram grew out of [koko](https://github.com/74mdi/koko), a Discord-style
chat app. The servers, channels, roles and invites are gone; the look, the
shared Rust core and the low resource budgets stay.

## Status

Early. [PROGRESS.md](PROGRESS.md) says where things stand and what is tested.
The server, the Rust core, the desktop client and the web client speak the
encrypted protocol. The Android and iOS apps are still being rebuilt on it.
Until v0.1.0, treat everything here as in flux.

## Layout

- `server/` - the server (Bun + TypeScript, SQLite)
- `kokogram-client-core/`, `kokogram-ffi/` - shared Rust core and mobile bindings
- `kokogram-client/`, `kokogram-ui/` - iced desktop client
- `android/` - Kotlin + Compose app
- `ios/` - UIKit app (iOS 12)
- `web/` - SvelteKit site and web client
- `design/` - one token source for every client

## Credit and license

Built by 7amdi. Licensed under [Apache-2.0](LICENSE), matching the
[vodozemac](https://github.com/matrix-org/vodozemac) crypto library
(see docs/decisions.md).
