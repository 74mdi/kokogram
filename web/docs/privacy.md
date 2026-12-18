# Privacy

## What the server stores

- Your username and an Argon2 hash of your password. Never the password.
- Session tokens, one per device, so you can sign out and be revoked.
- Each device's public keys and a batch of one-time public prekeys.
- Your chats (who is in them) and your per-chat flags: pinned, muted, archived.
- Your blocked users, privacy settings and appearance.
- Sealed messages that have not been delivered yet. They are ciphertext, kept per device until that device acknowledges them, and deleted after 30 days either way.

There is no email address, phone number, bio, status or display name, because Kokogram has none of those fields.

## What the server cannot read

Messages are end-to-end encrypted. Text, replies, edits, deletes and read state are sealed on your device with the Olm protocol (the Double Ratchet, from the audited vodozemac library) and opened only on the other person's device. The server holds ciphertext and nothing it could decrypt. After a device acknowledges a message, the server forgets it. There is no history on the server and no backup. A lost device means lost history.

Pictures from the web client travel inside the sealed message like text. The browser re-encodes each one before sealing, so camera metadata such as location is not sent.

## What the server can see

Who talks to whom, when, how big each message is, and from which address. Hiding that needs a different design. A server you do not trust could also swap a device's public keys to read the first messages of a new chat. Compare the safety number with the other person (the shield in a chat) to rule that out. The full threat model is in `docs/crypto.md` in the repository.

## What the clients keep

The desktop client keeps a local cache of messages and an outbox of unsent messages in its data directory. Nothing is sent to anyone except the server you signed in to. The website loads no third-party scripts, fonts, analytics or trackers.

## Deleting a message

Deleting removes the message from every client that shows it. Your copy goes at once, and a delete is
sent to the other person and to your other devices, so their copy becomes "message deleted" as well.
It is not a local hide, and it does not depend on them being online: if they are not, the delete goes
out when the connection is back.

The server keeps the ciphertext it already stored. There is no server-side message deletion, so deleted
means the clients stop showing it, not that every stored copy is gone.

Deleting holds for five seconds before it goes out, with an undo beside it, so a mistap can be taken
back. The web and desktop clients have this; the phone clients delete on the tap until they do. After that there is no way to restore the message on either side.

The hold is not a recall. The other person already has the message, because it was delivered when you
sent it; undoing a delete stops the delete, it does not take back the message they have already seen.

## Logs

The server has no message content to log. It prints start-up lines and internal errors to standard error.

## Push notifications

If you turn on notifications, the server stores your push endpoint (and for Web Push the browser's subscription keys). A push only says that a chat has something new. It carries no text and no sender name, and the Web Push payload is encrypted for your browser (RFC 8291). With UnifiedPush your distributor sees the chat id and the timing of messages, and its endpoint identifies you. Web Push goes through your browser vendor's push service, which sees the same timing. Remove an endpoint with `POST /api/push/remove`, or turn the toggle off in Settings. The server deletes endpoints the push service reports as gone.

## The web client's local storage

The web client keeps your session token, your device keys, a cache of messages, unsent messages and drafts in IndexedDB. The keys are wrapped by a non-extractable WebCrypto key, so a copied database does not open on its own. Script running on the page could still use them while you are signed in. Nothing is kept in cookies, and the token is not in `localStorage`. Be clear about what this does and does not protect. The protection against that is that no such script should run: the site sends a strict content security policy with no inline scripts, loads nothing from third parties, and draws message text with DOM calls that cannot create markup. If you share a computer, sign out: signing out clears the token, the cache, the outbox and the drafts in every open tab.

The cache holds the newest 300 messages of each of the 40 chats you used last. It is what lets the app open and show messages while you are offline.

## Tabs

All tabs of one browser profile share a single WebSocket. One tab holds it and passes messages to the others. If you close that tab, another tab takes over and asks the server for what it missed. This needs the Web Locks API. In a browser without it, each tab opens its own connection.
