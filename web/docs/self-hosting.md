# Self-hosting

The server is Bun, TypeScript and one SQLite file. It needs no other service. A small VPS is enough.

## Easy way

One script, two modes. On a Debian machine as root with systemd it sets up a service:

```
curl -fsSL https://kokogram.pages.dev/install.sh | sudo bash
```

Anywhere else (other Linux, macOS, a container, a shared box) it runs without root and keeps everything under `~/.kokogram`:

```
curl -fsSL https://kokogram.pages.dev/install.sh | bash
```

Portable mode listens on `$PORT` (default 8080) and runs in the foreground, so a container command or process manager can keep it alive. Run the script again to update. Read it first: it is `web/static/install.sh` in this repo. Portable mode was run against the published v0.1.0 release and the server came up. Service mode was only syntax-checked: it needs root and systemd, which I did not have.

## By hand

You need Bun 1.1 or newer.

```
cd server
```

There is nothing to install: the server has no dependencies.

## Run

```
KOKOGRAM_BIND=127.0.0.1:8080 KOKOGRAM_DB=/var/lib/kokogram/kokogram.db bun src/main.ts
```

Check it: `curl http://127.0.0.1:8080/healthz` prints `ok`.

## Put TLS in front

Messages are end-to-end encrypted, but the server speaks plain HTTP and WebSocket. Put a reverse proxy with TLS in front of it, or passwords and session tokens cross the network in the clear. With Caddy this is the whole file:

```
chat.example.org {
  reverse_proxy 127.0.0.1:8080
}
```

Caddy upgrades WebSocket connections on its own. With nginx, pass the upgrade headers:

```
location / {
  proxy_pass http://127.0.0.1:8080;
  proxy_http_version 1.1;
  proxy_set_header Upgrade $http_upgrade;
  proxy_set_header Connection "upgrade";
  proxy_set_header X-Forwarded-For $remote_addr;
  proxy_read_timeout 120s;
}
```

Then start the server with `KOKOGRAM_TRUST_PROXY=1` so rate limits use the real client address. Only set it when the server is reachable through your own proxy and nothing else.

## Run as a service

```
[Unit]
Description=Kokogram server
After=network.target

[Service]
ExecStart=/opt/kokogram/bun src/main.ts
WorkingDirectory=/opt/kokogram/server
Environment=KOKOGRAM_BIND=127.0.0.1:8080
Environment=KOKOGRAM_DB=/var/lib/kokogram/kokogram.db
Environment=KOKOGRAM_TRUST_PROXY=1
User=kokogram
StateDirectory=kokogram
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

## Back up

The database runs in WAL mode. Use SQLite's online backup so the copy is consistent:

```
sqlite3 /var/lib/kokogram/kokogram.db ".backup /backups/kokogram.db"
```

## Web client on another origin

If you host the web client on a different origin than the server, tell the server which origin may call it with `KOKOGRAM_CORS_ORIGIN`. See [Configuration](/docs/configuration).
