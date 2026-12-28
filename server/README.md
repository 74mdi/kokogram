# server

The Kokogram server: TypeScript on Bun, `bun:sqlite` (WAL), one WebSocket
with MessagePack frames plus REST JSON under /api. It is the only server;
there is no other server implementation.

## Run

```
cd server
bun install
KOKOGRAM_BIND=127.0.0.1:8080 KOKOGRAM_DB=kokogram.db bun src/main.ts
```

Configuration is environment variables: `KOKOGRAM_BIND`, `KOKOGRAM_DB`, `KOKOGRAM_TRUST_PROXY`, `KOKOGRAM_CORS_ORIGIN`,
`KOKOGRAM_REG_BURST`, and `KOKOGRAM_LOG_REQUESTS`.

`KOKOGRAM_LOG_REQUESTS=1` writes one line per request to stderr - method, path, status, milliseconds - and nothing else:
no query string, no header, no body. It is **off by default on purpose**. A request log is metadata (which chat, when,
how often) and metadata is what end-to-end encryption is meant to leave alone, so a server that does not need it for a
question should not keep it. The startup line says which way it went.

## Container

Every push to `main` builds `ghcr.io/74mdi/kokogram-server:edge` through GitHub Actions.
The image keeps its database in `/data`, exposes port 8080 and has a `/healthz`
healthcheck. For a local run:

```
docker run --name kokogram --restart unless-stopped -p 8080:8080 -v kokogram-data:/data ghcr.io/74mdi/kokogram-server:edge
```

The package is public on GitHub Container Registry, so Docker can pull it without a
repository checkout. Pin a published digest when you need a repeatable deployment:

```
docker pull ghcr.io/74mdi/kokogram-server:edge
docker pull ghcr.io/74mdi/kokogram-server@sha256:5f678d4036a5c4c046947b926e5135527fb345539528551aac0883efd583f267
```

## One-line install

```
curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash   # Debian with systemd, as a service
curl -fsSL https://kokogram.pages.dev/install.sh | bash        # anywhere else, no root, in the foreground
```

Service mode installs Bun to `/opt/kokogram`, runs the latest release as the systemd service `kokogram` and prints the server link. Portable mode keeps everything in `~/.kokogram`. Run either again to update. The script is `web/static/install.sh`. `server/run.sh` runs the server from a checkout.

## Model

A chat is a note to yourself or a direct message with one other person.
There are no servers, channels, invites or roles. The full wire format,
every REST call and the MessagePack frame order are in `web/docs/api.md`,
published at https://kokogram.pages.dev/docs/api.

## Push

UnifiedPush and Web Push both work. The payload only names the chat, never
text. Web Push bodies are encrypted for the browser (RFC 8291) and signed with
a VAPID key the server creates on first use; clients read its public half from
`GET /api/push/vapid`.

## Tests

```
bun run check              # tsc, no emit
bun run test               # unit tests, Bun only
bun run conformance        # black-box tests against a real server process
```

The conformance tests start a real server and talk to it over HTTP and
WebSocket: 63 checks covering auth, chats, messages, resume, typing,
read state, blocking, devices, settings and rate limits. The wire codec in
`src/msgpack.ts` is pinned byte-for-byte against the Rust
`kokogram-protocol` crate by golden-frame tests on both sides.
