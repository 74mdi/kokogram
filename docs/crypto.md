# Cryptography

Kokogram's end-to-end encryption lives in one Rust crate, `kokogram-crypto`. Every client uses it: the native core directly, Android and iOS over UniFFI, the web over a WASM build. There is no second implementation in TypeScript or anywhere else.

## The library: vodozemac

The crate is a thin layer over [vodozemac](https://github.com/matrix-org/vodozemac), the Matrix Foundation's Rust implementation of the Olm and Megolm protocols.

Why vodozemac and not libsignal:

- **Audit.** vodozemac was audited by Least Authority in 2022, and the findings were fixed. libsignal's core is widely deployed and reviewed in practice, but has no comparable published audit of the Rust library we would link.
- **Licence.** vodozemac is Apache-2.0. libsignal is AGPL-3.0, which would have forced the whole repo, server included, under the AGPL. Kokogram is Apache-2.0. The LICENSE file matches this choice.
- **WASM.** vodozemac builds to `wasm32-unknown-unknown` cleanly, which the web client needs. This matters for the one-crate rule.

What vodozemac gives us is Olm: a triple-DH key agreement and the Double Ratchet with Curve25519 keys, HKDF chains and AES-256-CBC with HMAC-SHA-256. That is the same primitive family as the Signal protocol's X3DH and Double Ratchet, and Signal's own design documents are the best public reference for the ideas. It is not libsignal's exact wire format and does not interoperate with Signal.

We use session config version 1 (truncated 8-byte MAC), the libolm-compatible and long-deployed variant.

## Keys and sessions

- Each **device** (each sign-in) generates a `DeviceIdentity`: a Curve25519 identity key and an Ed25519 signing key. A new device is a new identity with no old history.
- Each device publishes one **bundle**: identity keys, a signed prekey (signed with the Ed25519 key, verified by peers before any session opens), and a batch of 50 one-time prekeys. When the server hands a bundle to a peer it includes one one-time prekey and deletes it. Devices replenish as the server reports the count dropping.
- A session opens with triple-DH against the peer's identity key and one-time prekey (or the signed prekey when one-time keys are exhausted). After that, the Double Ratchet gives forward secrecy and break-in recovery per message.
- Everything inside the envelope stays inside: text, images, replies, edits, deletes, read state. The server sees sender, recipient device, size and time. It stores and relays opaque ciphertext only, per device, until the device acknowledges it, with a 30-day TTL for the undelivered.
- **Safety numbers**: the 60 digits shown on the safety screen come from both devices' identity keys hashed in sorted order, so they match on both sides. A changed key shows a visible warning.

## Key storage

This key protects the crypto state - the identity and session pickles - and nothing else. It does not protect a message
that has not been sent yet: see "Message text waiting to be sent" under the threat model below. Today the desktop core keeps that key in an owner-only file next to the database, so a copied database alone does not open, but anything running as the user can read both. On the web the key is wrapped (AES-GCM) by a non-extractable WebCrypto key held in IndexedDB, so a copied database does not open, but script running on the page can still use it while you are signed in. The target for the others is the OS keystore: Android Keystore, iOS Keychain, the desktop's secure storage. There is no key backup. A lost device means lost history, by design: the server never holds anything it could restore.

## Threat model, honestly

Protected:

- A passive or active attacker on the network between client and server, including someone who records everything now to decrypt later (forward secrecy).
- The server operator reading message content. The server holds ciphertext only. It still sees metadata: who talks to whom, when, how much, from where.
- One message key leaking does not expose past or future messages (the ratchet).

Not protected:

- **Server-side key substitution.** A malicious or compelled server can swap a device's published bundle for its own and man-in-the-middle the first session. The defence is the safety number screen: compare it out of band. This is the same standing Signal has; we are not better here.
- **Metadata.** Timings, sizes and contact graphs are visible to the server. Hiding them needs a different architecture than a store-and-forward messenger.
- **Endpoint compromise.** Malware on the phone or laptop reads plaintext. E2EE protects the path, not the endpoints.
- **A stolen unlocked device.** Keys sit in the OS keystore, but a running signed-in session can read messages.
- **Message text waiting to be sent.** A message is stored in the outbox as plain text and is sealed for each device only
  when it is sent. That is true of anything queued while offline, and of a message waiting for someone who has not
  installed the app yet, which can wait for as long as that takes. The owner-only key described above protects the crypto
  state, not the outbox: a copied database file opens the queued message text. The database is an ordinary SQLite file in
  the app's data directory, created with the process's default permissions (0644 in a test run, against 0600 for the key
  file), so what stands between it and a reader is the operating system's file permissions and disk encryption, not our
  own key. Making the outbox ciphertext at rest is a real change and has not been made; a message that is waiting can be
  discarded from its row, which is the only thing today that shortens how long it sits there.

## Failure handling

Decrypt failures surface as a sentence naming the sender and saying the message was dropped, never a raw error, and the other
side's next message opens a fresh session. Typed errors only (`CryptoError`); no unwrap, expect or panic in the crate's non-test code, clippy-denied.
