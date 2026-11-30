# Progress

Current state of the Kokogram build, kept honest. If something was not
run, it is marked **untested** or **compile-only**.

Last updated: 2026-11-30 (run 4).

Rust workspace after the chat rewrite: `cargo build --workspace` and
`cargo test --workspace` green (65 tests, 11 of them the crypto crate's
end-to-end suite), kokogram-ffi also green with
the `blocking` feature the iOS build uses. Web client: svelte-check,
vitest (43) and the production build were green at the rename commit;
its API layer still targets v1 routes and is rewritten in phase 3.

## Phase 0 - repo, pipeline, first deploy

- [x] Public repo created: https://github.com/74mdi/kokogram
- [x] Seeded from koko v4.3.1 (d349db9, includes the Android crash-loop
      fix) with a fresh history. Credit stays 7amdi.
- [x] gitleaks scan before the first push: clean.
- [x] Repo docs: LICENSE (Apache-2.0), README, SECURITY, CONTRIBUTING,
      CHANGELOG.
- [x] CI skeleton (gitleaks, rust workspace build+test, Bun server suite;
      android-tests and the iOS build run on manual dispatch).
- [x] Cloudflare Pages hello-world deploy (project `kokogram`), verified
      live at https://kokogram.pages.dev (/, /app/, /service-worker.js,
      /install.sh all 200).

## Phase 1 - rename, strip Discord code, Bun server protocol

- [x] Rename everything to kokogram (crates, packages, bundle ids,
      `KOKOGRAM_*` env vars, binaries, site, docs).
- [x] Drop the Rust server and db crates; Bun is the only server.
- [~] Delete servers, channels, categories, roles, invites, webhooks and
      the server rail. Done in the Bun server, kokogram-protocol,
      kokogram-client-core, the desktop UI (kokogram-ui) and the UniFFI
      layer (kokogram-ffi). Still open: the Android app, the iOS app and
      the web client still speak the v1 API; they compile but will not
      work against the new server until their rewrites (phases 3-4).
      The user sharpened this on 2026-11-30: delete anything Kokogram
      does not need, literally anything.
- [x] Bun server schema and protocol for 1:1 chats + note to self.
      Protocol v2 (Hello carries the version, old clients get an update
      error). 21 unit tests + 81 conformance tests, all run and green.
- [x] Auth routes: change password, list/revoke/revoke-others devices,
      typed-username account deletion, block/unblock, presence and
      read-receipt and typing toggles, per-chat pin/mute/archive.
      Conformance-tested.

## Phase 2 - E2EE

- [x] `kokogram-crypto` crate (decision: vodozemac, see docs/decisions.md
      and docs/crypto.md). Per-device identities, signed prekeys verified
      before session setup, 50-key one-time prekey batches with
      replenishment, triple-DH + Double Ratchet sessions, encrypted
      pickles for keystore storage, 60-digit safety numbers, opaque
      base64 wire frames. Typed errors, no unwrap/expect/panic outside
      tests (clippy-denied). 11 end-to-end tests run and green: both
      handshake paths, two-way conversation, out-of-order delivery,
      tampered signatures, strangers, foreign prekey frames, storage
      roundtrips, replenishment.
- [x] Server key-bundle endpoints: PUT /api/keys/bundle,
      POST /api/keys/otks (200 stored per device), GET /api/keys/count,
      GET /api/keys/:name (claims and consumes one-time prekeys, blocks
      close the key server both ways). 6 conformance tests, run and green.
- [x] Server protocol v3: the blind mailbox. Send carries one opaque
      ciphertext envelope per recipient device (1.7 MB max, 20 per send,
      byte-based rate limits); the server stores per device until acked,
      delivers waiting mail after Hello, sweeps undelivered mail after
      30 days. The old content frames (plaintext Send, Edit, Delete,
      Read) and server-side history are gone: messages and reads tables
      dropped (migration 3), /api/chats/:id/messages removed. Golden
      frames updated. 21 unit + 62 conformance tests, all run and green.
- [x] GET /api/keys/:name/devices lists a peer's devices and identity
      keys without claiming one-time prekeys; ?device=<id> claims for one
      device only. 63 conformance tests green.
- [x] kokogram-protocol v3 (golden frames match the server byte for byte).
- [x] client-core crypto integration, run against the real Bun server:
      per-device identity and bundle upload on login, one-time key
      replenishment, per-device fanout (peer devices plus your own other
      devices), prekey sessions, TOFU identity pins with a hard stop on a
      changed key (Event::KeyChanged, accept_key_change), sealed payloads
      for messages, edits, deletes and read sync, local history in SQLite
      (the server keeps none), local unread counts, envelope replay guard,
      broken-session recovery. 33 unit tests plus 4 end-to-end tests
      (two real clients and a second device against the real server, and a
      check that no plaintext reaches the server database) all green.
      Bug found by that test and fixed: one-time key ids were all
      u64::MAX, which the server rightly refuses.
      Gaps: the sealing key sits in a 0600 file next to the database
      (hosts with a hardware keystore should hand it in; Android does so
      in phase 4). A message queued before a peer adds a device does not
      reach that device. Read receipts to the other person are not sent,
      only read state to your own devices. The desktop UI shows safety
      number warnings as a notice only; the safety-number screen comes
      with phase 4. The Android and iOS apps are still the pre-rewrite
      code and do not build against the new core until phase 4.

## Phases 3-8

Not started. Web client, then desktop, Android, iOS; background delivery;
groups + packaging + site; full audit; v0.1.0 tag.

## Standing constraints

- Public repo: no secrets ever committed. gitleaks runs before every push
  and release.
- One host-anywhere install script for the server (no tied hosting).
- iOS 12: build and verify only; no device testing. Gaps get documented.
- Everything claimed in docs was actually run, or is marked untested.
