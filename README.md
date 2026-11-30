# Kokogram

A private messenger. 1:1 chats and a note to self, end-to-end encrypted,
with username and password accounts. Small groups are planned.

Kokogram grew out of [koko](https://github.com/74mdi/koko), a Discord-style
chat app. The servers, channels, roles and invites are being removed; the
look, the shared Rust core and the low resource budgets stay.

## Status

Early. The tree is the koko v4.3.1 codebase and still works like koko while
the rebuild runs in phases. [PROGRESS.md](PROGRESS.md) says where things
stand and what is tested. Until v0.1.0, treat everything here as in flux.

## Layout

- `koko-server-bun/` - the server (Bun + TypeScript, SQLite)
- `koko-client-core/`, `koko-ffi/` - shared Rust core and mobile bindings
- `koko-client/`, `koko-ui/` - iced desktop client
- `android/` - Kotlin + Compose app
- `ios/` - UIKit app (iOS 12)
- `web/` - SvelteKit site and web client
- `design/` - one token source for every client

Crates, packages and docs still carry the koko name; the rename to
kokogram is phase 1 and lands as its own commits.

## Credit and license

Built by 7amdi. Licensed under [Apache-2.0](LICENSE), matching the
[vodozemac](https://github.com/matrix-org/vodozemac) crypto library
(see docs/decisions.md).
