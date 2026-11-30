# Decisions

Why things are the way they are. Newest first.

## D8 (2026-11-30) - small groups: server-known membership, Megolm sender keys

Decided with the v0.3.0 slice.

- A group is a chat of kind `group` with a name, an owner and at most 8
  members. The server stores who is in it, the same way it already knows who
  is in a dm. It never sees a name for a message, a key or any content. This
  is new, documented metadata: the server learns the group's name and
  members.
- Each device that sends in a group makes one Megolm outbound session per
  group (`GroupSender` in `kokogram-crypto`). It hands the session key to
  every other member device inside a normal pairwise payload of kind
  `group_key`, so the key travels under the existing Olm sessions. Messages are
  then encrypted once with Megolm and sent as a `group_msg` payload.
- The wire format did not change. A Send still carries one envelope per target
  device, so a group message is the same ciphertext repeated per device. This
  is why groups are small, and why a picture in a group is bounded by the
  existing 6 MB per-send limit. A shared-body Send would save bandwidth but
  would change the byte-exact frames on both sides, which is not worth it at
  this size.
- Removing a member makes every remaining member device start a new sender
  session and redistribute its key, so the removed member cannot read what
  follows. Adding a member sends the current key from its present index, so
  the new member cannot read earlier messages. The server drops mail still
  waiting for a member who leaves.
- Only the owner adds or removes members. A member can leave. The owner
  cannot leave; deleting the account deletes the groups the owner made.
- A block does not break a group: the two blocked people share it, but they
  cannot fetch each other's keys, so they cannot read each other's messages.
- Clients older than 0.3.0 fail to parse a state that contains a group
  chat, so they must update before joining one.

## D7 (2026-11-30) - pictures and profile pictures live inside the sealed payload

Decided with the v0.2.0 slice.

- A picture message is a normal `msg` payload with an optional `image` field
  (WebP, JPEG, PNG or GIF, at most 800 KB, at most 4096 px a side). Older
  clients ignore the field and show the text, so nothing about the server or
  the envelope format changed.
- A profile picture is a new payload kind, `avatar`, with a 128 px square and
  a millisecond timestamp. It is sent to each chat and to the sender's own
  devices. A receiver applies it only to the person who sent it and keeps the
  newest by timestamp. The server sees ciphertext only, as with any message.
- Every client now parses an unknown kind as "ignored" rather than as a decrypt
  failure, so a newer client can add kinds without older ones showing errors.
  A payload with no kind at all is still a decrypt failure.
- The server's per-send limit rose to 6 MB (frame limit 8 MiB), because a
  sealed picture is one envelope per device.

## D6 (2026-11-30) - push without Google

Android uses a foreground service plus UnifiedPush, with no Firebase. The web uses Web
Push (RFC 8291, VAPID), which goes through the browser vendor's push service. The
payload only names the chat. iOS has no push: there is no Apple push key. The iOS 12
app asks for the voip background mode instead, which wakes it every 10 minutes to
reconnect and fetch (docs/ios-background.md).

## D5 (2026-11-30) - web client in the browser, same crypto crate

The web client runs `kokogram-crypto` as WebAssembly (wasm-bindgen 0.2.130, pinned in
CI) instead of a TypeScript port. One implementation of every primitive, as the spec
requires. The msgpack codec in `web/src/lib/msgpack.ts` is hand-written and pinned
byte for byte to the Rust `rmp-serde` output with golden frames.

## D4 (2026-11-30) - iOS is build + verify only

The jailbroken iPhone is not available for this project. The iOS 12 client
gets built and verified as far as Linux tools allow (compile, package,
static checks); anything that needs a device is documented as untested.
Decided by the user on WhatsApp.

## D3 (2026-11-30) - one host-anywhere install script

The hosted server does not run on a fixed box. The server ships with one
install script that works on any host (plus the systemd service,
auto-update and rollback from kokogram). Decided by the user on WhatsApp.

## D2 (2026-11-30) - seed from koko, fresh history

The repo starts as a copy of koko at d349db9 (v4.3.1 plus the Android
crash-loop fix) with no old commits and no fork link. Credit stays 7amdi.
A fresh history because Kokogram is a new project, not a fork; the koko
history is Discord-app history.

## D1 (2026-11-30) - crypto library: vodozemac

The end-to-end encryption uses [vodozemac](https://github.com/matrix-org/vodozemac),
Matrix's Rust implementation of Olm and Megolm.

Why vodozemac over libsignal:

- One Rust crate must serve the native core, UniFFI (Kotlin/Swift) and a
  WASM build for the web. vodozemac is pure Rust and builds clean for
  wasm32-unknown-unknown. libsignal has no supported browser WASM bridge
  (signalapp/libsignal#350).
- vodozemac had an independent public audit (Least Authority, 2022).
- Olm is X3DH plus the Double Ratchet for 1:1; Megolm is sender keys for
  groups. That is exactly the primitive set the spec asks for.
- License fit: vodozemac is Apache-2.0, so the repo is Apache-2.0.
  libsignal is AGPL-3.0, which would force the whole repo AGPL.

Cost we accept: the wire format is the Olm/Megolm family, not compatible
with Signal's own service. Kokogram runs its own protocol anyway.
