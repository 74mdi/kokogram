# Progress

Current state of the Kokogram build, kept honest. If something was not
run, it is marked **untested** or **compile-only**.

Last updated: 2026-11-30 (run 2).

## Phase 0 - repo, pipeline, first deploy

- [x] Public repo created: https://github.com/74mdi/kokogram
- [x] Seeded from koko v4.3.1 (d349db9, includes the Android crash-loop
      fix) with a fresh history. Credit stays 7amdi.
- [x] gitleaks scan before the first push: clean.
- [x] Repo docs: LICENSE (Apache-2.0), README, SECURITY, CONTRIBUTING,
      CHANGELOG.
- [ ] CI skeleton.
- [ ] Cloudflare Pages hello-world deploy (project `kokogram`).

## Phase 1 - rename, strip Discord code, Bun server protocol

- [x] Rename everything to kokogram (crates, packages, bundle ids,
      `KOKOGRAM_*` env vars, binaries, site, docs).
- [x] Drop the Rust server and db crates; Bun is the only server.
- [ ] Delete servers, channels, categories, roles, invites, webhooks and
      the server rail. Delete the code, not just the UI. The user sharpened
      this on 2026-11-30: delete anything Kokogram does not need, literally
      anything.
- [ ] Bun server schema and protocol for 1:1 chats + note to self.
- [ ] Auth routes: change password, list/revoke devices, delete account.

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
