# server

A second implementation of the kokogram server, in TypeScript on Bun. **The Rust server (`kokogram-server`) is the canonical one.** This one exists as an alternative for people who would rather run or read TypeScript. If the two ever disagree, the Rust server is right and this one has a bug.

It speaks the same protocol: the same REST routes, status codes and error messages, the same MessagePack WebSocket frames, the same SQLite schema. A database file written by one opens in the other, password hashes included. Clients cannot tell which one they are talking to.

## Run

```
cd server
bun install
KOKOGRAM_BIND=127.0.0.1:8080 KOKOGRAM_DB=kokogram.db bun src/main.ts
```

Configuration is the same environment variables as the Rust server: `KOKOGRAM_BIND`, `KOKOGRAM_DB`, `KOKOGRAM_TRUST_PROXY`, `KOKOGRAM_CORS_ORIGIN`.

## One-line install (Debian)

```
curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash
```

Installs Bun to `/opt/kokogram`, runs the latest release as a systemd service called `kokogram` (user `kokogram`, database in `/var/lib/kokogram`, settings in `/etc/kokogram.env`) and prints the server link. Run it again to update. The script is `web/static/install.sh`.

## What differs from the Rust server

- No Web Push. UnifiedPush works. `/api/push/key` answers 404 like a Rust build without the `push` feature, and `webpush` endpoints are stored and ignored.
- Ping and dead-connection timing come from Bun's own idle handling and only approximate the Rust server's 25 second ping and 70 second timeout.
- Speed and memory are not measured, and no claim is made that it matches Rust. Expect more memory than the Rust binary.

## Tests

```
bun run check              # tsc, no emit
bun run test               # unit tests, Bun only
bun run conformance        # black-box tests against this server
bun run conformance:rust   # the same tests against the Rust server
```

The conformance tests start a real server process and talk to it over HTTP and WebSocket. They run unchanged against either server (`KOKOGRAM_SERVER=bun|rust`), and that is what keeps the two honest. Build the Rust server first with `cargo build -p kokogram-server`, or point `KOKOGRAM_RUST_BIN` at a binary.
