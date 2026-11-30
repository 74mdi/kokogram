# Progress

Current state of the Kokogram build, kept honest. If something was not
run, it is marked **untested** or **compile-only**.

Last updated: 2026-11-30 (run 3).

Rust workspace after the chat rewrite: `cargo build --workspace` and
`cargo test --workspace` green (54 tests), kokogram-ffi also green with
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

- [ ] `kokogram-crypto` crate (decision: vodozemac, see docs/decisions.md).
- [ ] Key bundles, per-device identities, 1:1 encrypted messages.

## Phases 3-8

Not started. Web client, then desktop, Android, iOS; background delivery;
groups + packaging + site; full audit; v0.1.0 tag.

## Standing constraints

- Public repo: no secrets ever committed. gitleaks runs before every push
  and release.
- One host-anywhere install script for the server (no tied hosting).
- iOS 12: build and verify only; no device testing. Gaps get documented.
- Everything claimed in docs was actually run, or is marked untested.
