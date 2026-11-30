# Changelog

All notable changes to Kokogram are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
uses [semantic versioning](https://semver.org/).

## [Unreleased]

### Added

- A blind-mailbox server on Bun: ciphertext per device until acknowledged, deleted
  after 30 days. Web Push (RFC 8291 with VAPID) and UnifiedPush.
- End-to-end encryption through one Rust crate, `kokogram-crypto` (vodozemac, Olm),
  used natively, over UniFFI and as WebAssembly.
- Clients on the chat model: desktop (iced), web (SvelteKit), Android (Compose) and
  iOS 12 (UIKit). The note to yourself, direct messages, replies, edits, deletes,
  safety numbers, pin, mute and archive.
- One install script for the server: a systemd service on Debian, or a portable
  run-anywhere mode without root.

### Changed

- Started from the koko v4.3.1 tree with a fresh history. Servers, channels, roles and
  invites are gone. See docs/decisions.md.
