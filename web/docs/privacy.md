# Privacy

## What the server stores

- Your username and an Argon2 hash of your password. Never the password.
- Session tokens, one per device, so you can sign out and be revoked.
- Your chats: a note to yourself and your direct messages.
- Message text, author, time, edits and deletes.
- Read positions, so unread counts match across your devices.
- Your per-chat flags (pinned, muted, archived), your blocked users, your privacy settings and your appearance.

There is no email address, phone number, avatar, bio, status or display name, because Kokogram has none of those fields.

## End-to-end encryption is not implemented yet

Message text is stored as plain text in the database. The person who runs the server can read every message in every chat. TLS protects messages on the way to and from the server only if the operator sets it up. Do not use Kokogram for anything that must stay secret from the server operator.

End-to-end encryption with the Signal protocol is the plan (see the roadmap in PROGRESS.md), built on the audited vodozemac crate. Until it ships, the paragraph above is the truth.

## What the clients keep

The desktop client keeps a local cache of messages and an outbox of unsent messages in its data directory. Nothing is sent to anyone except the server you signed in to. The website loads no third-party scripts, fonts, analytics or trackers.

## Logs

The server does not log message content. It prints start-up lines and internal errors to standard error.

## Push notifications

If you register a push endpoint, the server stores the endpoint URL (and for Web Push the subscription keys) so it can notify you when you have no client connected. A push carries only a chat id and a message id, never message text or a sender name. With UnifiedPush your distributor sees those two ids and the timing of messages, and its endpoint identifies you. Web Push endpoints are stored but never sent to: payload encryption and VAPID are not implemented in the Bun server. Remove an endpoint with `POST /api/push/remove`, and the server itself deletes endpoints the push service reports as gone.

## The web client's local storage

The web client keeps your session token, a cache of recent messages, unsent messages and drafts in IndexedDB. Nothing is kept in cookies, and the token is not in `localStorage`. Be clear about what this does and does not protect. Any script that runs on the page can read IndexedDB, just as it could read `localStorage`. The protection is that no such script should run: the site sends a strict content security policy with no inline scripts, loads nothing from third parties, and draws message text with DOM calls that cannot create markup. If you share a computer, sign out: signing out clears the token, the cache, the outbox and the drafts in every open tab.

The cache holds the newest 300 messages of each of the 40 chats you used last. It is what lets the app open and show messages while you are offline.

## Tabs

All tabs of one browser profile share a single WebSocket. One tab holds it and passes messages to the others. If you close that tab, another tab takes over and asks the server for what it missed. This needs the Web Locks API. In a browser without it, each tab opens its own connection.
