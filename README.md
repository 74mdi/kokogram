# Kokogram

A private messenger. 1:1 chats and a note to self, end-to-end encrypted,
with username and password accounts. Small groups (up to 8 people) are end-to-end encrypted with sender keys.

Kokogram grew out of [koko](https://github.com/74mdi/koko), a Discord-style
chat app. The servers, channels, roles and invites are gone; the look, the
shared Rust core and the low resource budgets stay.

## Status

Early. [PROGRESS.md](PROGRESS.md) says where things stand, what was run and
what was only built, and [docs/features.md](docs/features.md) says per feature
and per client how it was verified. The server, the Rust core, and the desktop,
web, Android and iOS clients all speak the encrypted protocol. The web client is
the most tested one. The Android app is driven on an emulator, by hand and on a
nightly that lands hours late; the iOS app builds in CI when a macOS runner is
handed out, and has not been run on a device. Treat everything here as
pre-release.

### A device only sees what was sent after it existed

Every device gets its own keys, and a message is sealed to the devices that existed when it was sent. Signing in on a
second device therefore starts with empty conversations, and a device that was removed and added back starts empty
too. Nothing that was sent before that device existed can be read by it. That is the encryption working, not a
failed sync.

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

## Pushing

The hooks live in `.githooks/`. Run `git config core.hooksPath .githooks` once per clone; the pre-push hook refuses a push that would put anything but `main` on `main`.
