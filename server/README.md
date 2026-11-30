# server

The Kokogram server: TypeScript on Bun, `bun:sqlite` (WAL), one WebSocket
with MessagePack frames plus REST JSON under /api. It is the only server;
the Rust server was dropped when Kokogram forked off koko.

## Run

```
cd server
bun install
KOKOGRAM_BIND=127.0.0.1:8080 KOKOGRAM_DB=kokogram.db bun src/main.ts
```

Configuration is environment variables: `KOKOGRAM_BIND`, `KOKOGRAM_DB`, `KOKOGRAM_TRUST_PROXY`, `KOKOGRAM_CORS_ORIGIN`.

## One-line install (Debian)

```
curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash
```

Installs Bun to `/opt/kokogram`, runs the latest release as a systemd service called `kokogram` (user `kokogram`, database in `/var/lib/kokogram`, settings in `/etc/kokogram.env`) and prints the server link. Run it again to update. The script is `web/static/install.sh`.

## Model

A chat is a note to yourself or a direct message with one other person.
There are no servers, channels, invites or roles. The full wire format,
every REST call and the MessagePack frame order are in `web/docs/api.md`,
published at https://kokogram.pages.dev/docs/api.

## Push

UnifiedPush works: the distributor gets a small JSON payload with the chat
and message ids, never text. Web Push endpoints are accepted and stored so
web clients keep working, but payload encryption and VAPID are not
implemented, so nothing is sent to them. `/api/push/key` answers 404.

## Tests

```
bun run check              # tsc, no emit
bun run test               # unit tests, Bun only
bun run conformance        # black-box tests against a real server process
```

The conformance tests start a real server and talk to it over HTTP and
WebSocket: 81 checks covering auth, chats, messages, resume, typing,
read state, blocking, devices, settings and rate limits. The wire codec in
`src/msgpack.ts` is pinned byte-for-byte against the Rust
`kokogram-protocol` crate by golden-frame tests on both sides.
