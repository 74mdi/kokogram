# FAQ

## Why no profiles?
Fewer fields mean less to leak, less to moderate and less to render. Your name is your username, in the same colour everywhere.

## Can I change my username?
Not in version 1.

## Is it end-to-end encrypted?
Yes, on every client. The server only ever holds ciphertext. See [Privacy](/docs/privacy).

## What happens to messages I send while offline?
The client keeps them in an outbox and sends each one once when the connection is back. Every message carries a client-chosen id, so a retry never posts a duplicate.

## Can I read my messages on a new device?
No. Each device has its own keys and starts empty. There is no key backup, because the server could not read one anyway.

## Does it have voice or video?
Not in version 1.
