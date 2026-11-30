# Configuration

The server reads these environment variables once at start.

| Variable | Default | Meaning |
| --- | --- | --- |
| `KOKOGRAM_BIND` | `0.0.0.0:8080` | Address and port to listen on. |
| `KOKOGRAM_DB` | `kokogram.db` | SQLite database file. Created on first start. |
| `KOKOGRAM_TRUST_PROXY` | off | Set to `1` to take the client address from `X-Forwarded-For`. Only behind your own reverse proxy. |
| `KOKOGRAM_CORS_ORIGIN` | off | Origins a browser may call the API from, comma separated, for example `https://chat.example.org`. `*` allows any origin. Tokens are sent in a header, not a cookie, so no ambient credentials are exposed. |

## Limits

Fixed in this release.

| Limit | Value |
| --- | --- |
| Username | 3 to 32 characters, `a-z 0-9 _ . -`, stored lower case |
| Password | 8 to 128 bytes |
| Message text, checked by the client before it seals | 4000 bytes |
| One sealed envelope | 1.7 MB |
| Envelopes in one send | 20, one per recipient device |
| Envelopes in one send, together | 6 MB |
| WebSocket frame | 8 MB |
| REST request body | 16 KB |
| Undelivered ciphertext | kept 30 days, then deleted |
| Registration | 5 per hour per address |
| Sign in | 10 per minute per address, 10 per five minutes per username |
| Messages and other socket actions | burst of 20, then 5 per second |
| Push sends | 3 in a burst, then 3 per minute, per user |
