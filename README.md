# Koko

Koko comes from "coucou", the friendly French hello.

A small Discord-style chat app. Servers, channels, direct messages, invites and simple roles. Accounts are a username and a password. There are no profiles, avatars, display names or nicknames.

## Screenshots

Desktop client (Linux, 3840 x 2160), a channel and the appearance dialog:

![Desktop chat](docs/screenshots/desktop-chat.webp)
![Desktop appearance dialog](docs/screenshots/desktop-settings.webp)

Android app on an emulator set to a Galaxy S24 Ultra screen (1440 x 3120, 505 dpi), system bars cropped, a channel and the appearance sheet:

<img src="docs/screenshots/android-chat.webp" alt="Android channel" width="260"> <img src="docs/screenshots/android-appearance.webp" alt="Android appearance sheet" width="260">

## No end-to-end encryption

Messages are not end-to-end encrypted. The server stores message text in plain form in SQLite, and whoever runs the server can read it. Use TLS in front of the server (a reverse proxy such as Caddy or nginx), because passwords and tokens cross the wire. Passwords are hashed with Argon2 on the server. End-to-end encryption is planned work, not shipped work.

## What is in the repo

| Path | What it is | State |
| --- | --- | --- |
| `koko-protocol` | Wire types, MessagePack frames over WebSocket, JSON over REST | works, tested |
| `koko-core` | Username and message rules shared by every part | works, tested |
| `koko-db` | SQLite (WAL) storage, Argon2 accounts | works, tested |
| `koko-server` | axum + tokio server, `/ws` realtime, REST, rate limits, optional CORS, optional push (`--features push`) | works, tested |
| `koko-server-bun` | Second, alternative server in TypeScript on Bun. Same protocol and database, no Web Push. Rust is canonical. See `koko-server-bun/README.md` | works, same black-box tests as Rust |
| `koko-client-core` | Client logic: REST, WebSocket, resume, outbox, local cache | works, tested end to end |
| `koko-ui`, `koko-client` | Desktop client in iced, four themes | works, tested live under Xvfb |
| `koko-ffi` | UniFFI bindings of the client core, used by Android (Kotlin) and iPhone (Swift) | works, tested |
| `koko-platform` | Config folder, start-at-login and notifications for Linux, Windows and macOS | tested, only Linux run by hand |
| `android/` | Native Android app (Kotlin, Compose) | builds in CI, tried on an emulator |
| `ios/` | iPhone app (UIKit), unsigned `.ipa` from CI | compiles in CI, never run |
| `design/` | One design system (tokens, icons, Paper Mono) for every client | generated outputs checked by `gen.py --check` |
| `web/` | SvelteKit site, docs and web client. You build and host it yourself. | see its own README |

Not done: push on iPhone, themes and member management on iPhone. The tray icon on all three desktop systems only compiles in CI, I haven't seen it run. The page "Clients" in `web/docs/clients.md` says what each client can and can't do, and `docs/android-parity.md` lists the Android gaps one by one.

## Build and run

Requirements: Rust stable, a C compiler (SQLite is bundled), curl. Details and a curl walkthrough are in `README-RUN.txt`.

    cargo test --workspace
    cargo build --release -p koko-server
    KOKO_BIND=127.0.0.1:8080 KOKO_DB=koko.db ./target/release/koko-server

Server settings (environment variables):

- `KOKO_BIND` address to listen on, default `0.0.0.0:8080`
- `KOKO_DB` SQLite file, default `koko.db`
- `KOKO_TRUST_PROXY=1` read the client IP from `X-Forwarded-For`; only behind your own proxy
- `KOKO_CORS_ORIGIN` origins allowed to call the API from a browser, comma separated, or `*`. Off by default. Needed when the web client is hosted on a different origin than the server. Tokens are sent in a header, not in cookies.
- `KOKO_VAPID_SUBJECT` contact URI for Web Push (`mailto:...`); only with `--features push`

Push notifications (UnifiedPush and Web Push, offline users only, minimal payload) are compiled in with `cargo build --release -p koko-server --features push`. Details in `web/docs/api.md`.

Desktop client: `cargo run --release -p koko-client`.

## Downloads

Pushing a `v*` tag makes GitHub build everything and attach it to the release: the server, desktop clients for Linux, Windows and macOS, the Android APK, and an unsigned iPhone `.ipa`, with a checksum file. Desktop packages: `.deb`, `.rpm` (Fedora), AppImage, Flatpak bundle, Arch PKGBUILDs (`koko-bin` and from-source `koko`, not on the AUR) and a Windows installer with desktop and Start menu shortcuts. The Linux ones add koko to the app menu. Sources are in `packaging/`. Install commands are on the site's download page. The `.ipa` needs TrollStore, a jailbreak or your own signing before a phone will take it.

## Resource budgets

Server idle under 30 MB, desktop client under 80 MB. Measured in a 1 CPU sandbox: run `scripts/bench.sh` to print server idle and peak RSS, desktop idle 23 to 24 MB RSS with the software renderer. Android budgets (service 50 MB, interface 120 MB) are not verified: the emulator I have can't give a fair number.

## License

MIT. Paper Mono is SIL OFL 1.1, see `design/fonts/OFL.txt`.
