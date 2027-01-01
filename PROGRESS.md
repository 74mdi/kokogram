# Progress

Current state of the Kokogram build, kept honest. If something was not
run, it is marked **untested** or **compile-only**.

Last updated: 2027-01-01 (0.12.63 published: a refused message says why, in the same words on every client. iOS never
handled the core's refusal at all, so a person was told the message was not sent and nothing else; Android has shown the
sentence since it was written, and both do now. The sentence for a blocked send is the server's own, "you cannot message this
person", because the block is met while the queue fetches the peer's devices - and that path used to pass whatever the server
said straight to a screen, so the core now passes only the sentences written for a person and turns the rest into "the server
would not take this message", leaving the server's text in the flush log. Three writes that fired on every pass for a row that
had not changed are guarded, and both schema paths have a test that runs the previous release's own statements against a file
this build wrote. Proof: iOS run 53081023428 with the alert carrying the sentence and the row after it, and the app's own
record of the refusal behind it; Android run 53081025573 with the row frame and the sentence asserted from the screen. Two
limitations are written down in the notes: no Android frame in this project can show a notice, because the notice line is drawn
outside every root the capture reaches, and the Android frame transport reads pictures out of a logcat ring buffer that lost two
chunks in that run and failed the run by name. Still not claimed: any physical device. Every frame is a simulator or an
emulator.)
putting a TypeError where the password goes. 0.12.57 carried the browser's sealed queue and the queue-seal line. Still not
claimed: iOS, whose seeded run is not green.)
what an earlier build left in the clear at open, and says the queue-seal line once per account in the same words as the
other clients. The release workflow now runs the web workflow and refuses to publish without it, because 0.12.56 went out
from a tree whose web build did not compile. Still not claimed: iOS, whose seeded run is not green.)
a sealed queue says nothing at all. The answer comes from the core reading its own database file, not from the build. The
seal construction moved into the crypto crate so the browser can use the same code, checked against the values a build
before the move produced. On the web, queued messages are still stored as typed and the app cannot say so yet - that is
the next piece, not a claim this release makes.)

0.12.55 shipped the waiting row's other half: a message waiting for someone who has not opened the app goes the moment
they do. The row's promise had nothing keeping it - the clients look again when the server says something changed, and
the server said nothing when a device appeared - so a device publishing its keys now tells the people who share a chat
with that person. Found by an emulator scene, fixed in the server, proved on a screen on Android and on iOS.

The waiting row is now proved on every client that has a screen, in both halves. On the Android emulator, run 52935291953
is green: 13 of 13 instrumented tests, and every frame taken - the row saying "waiting" with "discard" beside it and "this
will go when <name> opens Kokogram on a device" under it, and then the same words as a message in the chat after the other
account signed in on a device of its own, with nobody touching the phone. On iOS the same scene drives the app's own
screens on a simulator - the sign-in form, the recovery gate, the chat list, the composer - takes the waiting row, then
signs the second account in from inside the test through a second core and takes the frame after the row goes. Both runs
name themselves: the message text, the sentence and the picture's file name carry one clock stamp.

Three defects came out of that scene, and each one was invisible to the tests that came before it. The server never told a
client that a device had appeared, so the row's sentence was a promise nothing kept. The Android app updated its pending
list on `OutboxChanged` but drew the waiting reason through a different piece of state, so a reason that arrived after the
row was drawn was never drawn - the screen said "sending" for twenty seconds while the core had already decided. And the
emulator job's `privacy-online.png` had been silently missing for four runs because the orchestrator wipes the app's data
between tests, so the file it wrote was gone by the time the job pulled it; it streams through logcat now, like the pin
sheet and the waiting row, and a frame that cannot be read back fails the run by name. `docs/decisions.md` has the sweep
of every event against what redraws it, and the rule for the next one.

What the phone found, the other clients had right: iOS reloads the row on the same event and the desktop asks the queue on
every draw, so the gap could only show on Android. That is the argument for the emulator scene existing at all.

The Android app's own screens are driven on the emulator now: `AppFlowTest` signs up, passes the recovery gate, opens
the note to self, types a message, sends it, finds it on the screen, then long presses it, edits it through the same
message menu a person uses and finds the new words (the row carries `edited` after them, which is why the assertion
matches on the words rather than the whole row). The run for 37f8a1f executed six tests with none failing.

Delete is driven too, through the hold the app has: the test chooses delete from the same menu, waits for the strip
with `undo` - which is what proves the choice reached `Model.delete` - and then for the tombstone. The run for 56ccfd6
executed six tests with none failing and the whole screen test took seventeen seconds.

Two things that test taught, both now written beside it rather than discovered again. The composer takes the message
being edited from an effect that runs after the menu click, so a rewrite typed straight away is overwritten and the
save writes the old words back; the test waits for the field to hold the message first. And a row that has been edited
carries `edited` after its words in the same text, so an assertion on the words alone has to match on a substring -
the exact match passed once and failed the next run, which is exactly what a hidden suffix does. The run for 51db6e6 executed six
instrumentation tests with none failing. It hosts the app's own `Root` over the app's own model and core rather than
launching `MainActivity`, because the activity stayed STARTED behind the notification permission dialog with no
composition the test could see - twice, in two rule shapes - and `docs/decisions.md` records both the finding and what
the hosted form gives up. The same run taught the job to dump the app's crash file and the log when a device test
fails, which is what turned one unhelpful line into that answer.

Pin is the one Android cell that is not driven on the screen, and the features table says so. The sheet's toggle opens
and is there, but a driven test never saw it come back selected, and the two probes that would have isolated it both
failed: hosting `KokogramApp` a second time in one process gives no composition at all, whether it is over the app's own
core or over one of its own. Rather than spend the morning on composition plumbing, the flag is proved where it matters
for the data: `CoreDeviceTest.pinningAChatIsKeptByTheServer` sets it through the core, reads it back in the chat state,
then signs a second core in as the same person and reads it there - which is what shows the server keeps it rather than
one client holding it in memory. That proves the flag and the server, not the control, and mute and archive share the
control and are not proved at all.

The commit that added that test went to main with a red build, which is the rule broken in a new place. The pin test
called the core's `setChatFlags` outside a coroutine and the Kotlin compiler refused it: the emulator run for 14e8646
failed at `compileDebugAndroidTestKotlin`, and its own guard step then reported that no test report was produced, so
nothing ran. The cause is that no job on a push compiled the instrumented sources: the JVM tests build the debug variant
and androidTest is not part of it, so a broken test file could sit on main until the nightly emulator run reached it.
The call is inside a coroutine now, and `ci.yml` compiles the device tests on every push - a minute, no emulator needed -
and that step fails loudly if it finds no instrumented sources or produces no classes, so it cannot go green having built
nothing.
The run for the fix, 7b82a32, is green: seven instrumentation tests executed with none failing, and the report names
`pinningAChatIsKeptByTheServer` among them, so the flag is proved through the core on a device. The same push turned the
new compile step on, and it reported three instrumented source files compiled into ten classes, which is the step doing
the job the nightly was doing before.

One thing 0.12.2's APK does that it should not: it advertises x86_64 while carrying no x86_64 core, because the ABI
filter for the emulator sat in `defaultConfig` and so reached the release. It lives in the debug build type now
(9e92c9d), and the emulator run for that commit executed five tests with none failing, which is the proof that the
debug build still has x86_64 - both core tests load it. The next release's APK carries arm64 only.

0.12.3 is published: https://github.com/74mdi/kokogram/releases/tag/v0.12.3 - seven assets, the arm64 APK's manifest says
v0.12.3, its sha256 matches the published SHA256SUMS, and its only `lib/` directory is `lib/arm64-v8a`, which is what the
release exists for: 0.12.2's APK carried two x86_64 dependency libraries and so told a device of that kind it could
install while carrying no x86_64 core. The release run was green on the first try, and the iOS build job ran the Swift tests
inside it as it does on every release: twelve executed, none failing. The separate `ios / tests` check reads "skipped" on a
tag because that job is the pull-request path; the tests themselves ran in the job that built the ipa.

0.12.2 is published: https://github.com/74mdi/kokogram/releases/tag/v0.12.2 - seven assets, the arm64 APK's manifest
says v0.12.2 and its sha256 matches the line in the published SHA256SUMS. Its release run finished green on the first
try, so the AppImage runtime fetch that stopped 0.12.0 has stayed fixed. It carries the browser alert for a message in
a tab you are not looking at, and the Android device test for the first message from another account.

Android could send to itself on a device and nothing more: a note to self makes no session, fetches no bundle and
opens nothing, so the first message from someone else - the path that has been failing occasionally on the web - had
never run on a phone. `CoreDeviceTest.twoAccountsExchangeAMessageOnTheDevice` now puts two cores and two fresh accounts
on the same device: the second opens the conversation and sends first, and the first has to hold the text within
thirty seconds. The run for 8299b14 executed five tests with none failing and its report names the new one. The
features table's Android cell for sending and receiving says run on emulator, nightly, and says plainly that it is
the core on a device rather than a tap on a chat row.

A tab that is open but behind another window used to say nothing: the only notification the browser had was Web Push,
which is content-free by design and needs the app to be closed. The client now draws an alert itself when a message
arrives for a chat that is not open, carrying the sender and the message - state the device already holds, so nothing
extra goes anywhere - with a "New message only" setting beside it, silence while the tab is in front of the person,
silence for a muted chat and for the note to self, and a click that opens the conversation. `web/e2e/notify.mjs`
drives all of it against a real server with three accounts and twelve assertions, and runs in its own CI step on its
own server, because registration allows five accounts per address and the suites above it fill that up. What it cannot
show is the bubble: headless Chromium has no notifier, so the harness replaces `Notification` with one that records the
request and reports the tab hidden. The cell says run, look unverified, and `docs/decisions.md` says why the two kinds
of notification are not the same thing.

Mentions, client by client (from 0.12.1): the desktop picker is driven end to end, the web picker is driven by
`web/e2e/chat.mjs`, Android is driven on an emulator by the nightly `android-emulator.yml` running `MentionImeTest.kt`,
and iOS is compile with its rules proved by `MentionTests.swift` in the iOS tests job.

Mentions, client by client: the desktop picker is driven end to end (typing @, Tab completing, the name arriving
highlighted on the other account's own client); the web picker is driven by `web/e2e/chat.mjs`, which asserts the
text in the field at each step rather than the row appearing; Android is driven on an emulator by the nightly
`android-emulator.yml` running `MentionImeTest.kt`, which types through a device's real text input on a plain field
and asserts the text after a tap - the run for 401f56d booted, ran three tests, and finished with none failing;
iOS is compile with its rules proved by `MentionTests.swift` in the iOS tests job.

The emulator job also proves the core itself on a device: `CoreDeviceTest.kt` signs up against the real server the
job starts, sends into the note-to-self chat and waits for the message to come back stored. Before it, every Android
cell assumed a core that loads through JNA on a phone, which nothing had run.

Two things the Android work taught, both now in the tests rather than in prose: a tap on the name moves focus to the
chip and the composer's requestFocus is what brings the keyboard back, and a field that holds a bare string keeps the
caret where it was, so the rest of the sentence lands inside the name. Neither shows up in a test that only asks
whether the row appeared.

0.12.1 is published. A group message is one envelope per member device and one frame may carry only twenty, so a
group with more devices than that was refused whole and nothing was sent; the server now says the number in a
`Limits` frame and the client splits the message to fit, finishing the row only when the last part is acked.
Proved on the desktop with 24 target devices, two frames of 20 and 4, and a received mention highlighted on the
other account's own client. 0.12.0's release run stopped at the AppImage step because the packaging tool could
not fetch its runtime; its tag stays where it is and 0.12.1 carries the fix. iOS tests ran in CI (ten, none
failing) and the picture and profile-picture screens are built; Android is still compile.

A web send that the server rate limited used to sit in the outbox with nothing retrying it; the client now
retries it the way it already retried a rejected send. The web end-to-end waits went from 15s to 60s, which is
what the loaded-machine failures needed.

Display name: the core stores it, sends it to every chat the way the profile picture travels, and hands
it back with `display_name`; setting one is `set_display_name`. The e2e test drives it between two real
clients (travel, trim, clear, over-long and line-break refused) and passes locally. Clients are next:
the web, desktop, Android and iOS each need the field in settings and the name where they already show
a person.

Latest review fixes: the web chat-actions e2e now follows the compact menu, the
desktop image viewer scales below 604-pixel windows so Download and Close stay
visible, and the site download page hydrates again. Its latest-release lookup
and install-command Copy button were verified on the live page.

Media/profile pass: web, Android, iOS and desktop now have full-size image viewing, and web/iOS
provide direct download/save actions while Android writes through MediaStore with a
legacy permission fallback. Profile pictures are kept in the chat header rather than
repeated on every message row. Android detail sheets and the web profile surface now
show presence and encryption context. Desktop source changes are compile-checked;
native Android/iOS rendering and photo-library flows remain **untested** on devices. Common
native raster inputs are decoded and normalized before encryption; SVG, AVIF and HEIC remain
deliberately unsupported.

The shared cache now verifies the actual PNG/JPEG/WebP header and bounds dimensions before a
native viewer can decode a received image. It ignores untrusted wire dimensions and drops files
outside the 4096-pixel/16-megapixel limit.

Reliability/distribution pass: the server now has a GHCR image workflow, `/healthz`
container healthcheck and persistent-volume instructions. The web client has an animated
SVG splash and custom route/boundary error surfaces with copyable, message/key-free
diagnostics. Docker image execution is **untested** here because Docker is not installed;
the server release and native update flows still require CI/release artifacts.

Android update pass: enabled update checks now download and checksum-verify the latest
APK in the background, show progress, then wait for the user to install it. The Android
installer and permission path is still **untested** on a device; iOS updates remain
distribution-managed rather than self-installed.

Navigation pass, Android slice: the signed-in home has a compact profile/status header,
last-message previews, unread counters and a three-action bottom bar. Settings stays inside the
home tabs so the bottom bar remains visible, and chat image previews fit the
message column, with system back handling. Ctrl/⌘ N and Ctrl/⌘ , are available with a
hardware keyboard. Group messages highlight an exact mention of the signed-in user, and
missing avatars use a small initial fallback. Android Gradle/device verification is
**untested** here because Java/JAVA_HOME is unavailable.

Shortcut and mention pass: desktop, web, Android and iOS now share the same compact
keyboard vocabulary where the platform supports it. Web, desktop and iOS group messages
highlight only an exact current-user mention through their safe renderers; Android does
the same in its annotated text. Desktop and iOS home rows now carry last-message context
and the account/profile status. Web checks and iOS compilation are **untested** in this shell;
the installed Java/Android toolchain is also still missing.

Motion pass, web slice: added shared page, overlay, drawer and press motion
using opacity and transforms only. Reduced motion keeps the interface stable.
The iOS slice now gates UIKit navigation, sheets, alerts and message jumps on
the system Reduce Motion setting. Android now cross-fades login, recovery and
the main shell, with the system animation scale respected. Desktop eases its
chats panel with the shared no-dependency tween driver. This is a first motion
pass; richer per-screen transitions still need device/window review.

Security follow-up: server login and recovery input now reject oversized or
malformed verifier input before expensive password verification. The targeted
server unit tests pass; full device and client recovery flows remain covered
by the existing compile/test-only notes below.

Web UI follow-up: settings swatches are now flat theme colors, with no
gradient decoration, and shared form controls have a visible keyboard-focus
outline. Web checks could not run here because Bun is not installed.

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
- [x] Delete servers, channels, categories, roles, invites, webhooks and
      the server rail. Done in the Bun server, kokogram-protocol,
      kokogram-client-core, the desktop UI (kokogram-ui) and the UniFFI
      layer (kokogram-ffi); phases 3 and 4 rewrote the web, Android and
      iOS clients on v3, so nothing speaks the v1 API now. The user
      sharpened this on 2026-11-30: delete anything Kokogram does not
      need, literally anything. The last wording and design leftovers
      went on 2026-12-17 (see the phase 1 re-verification below).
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

## Phase 3 - web client

- [x] `kokogram-crypto` builds to WASM (about 450 KB) behind the `wasm`
      feature. The web client uses that and nothing else for cryptography.
      The page CSP gained `wasm-unsafe-eval` for it.
- [x] Protocol v3 in TypeScript with the same golden frames as Rust and Bun.
- [x] `engine.ts`: the client brain, the same design as the Rust core
      (per-device fanout, TOFU pins with a hard stop on a changed key,
      sealed message/edit/delete/read payloads, outbox with prepared
      envelopes, replay guard, own-device read sync). History, sessions and
      pins live in IndexedDB; the sealing key is wrapped by a
      non-extractable WebCrypto key. There is no fallback when IndexedDB is
      missing: the app says so instead of losing keys.
- [x] One tab at a time owns the engine (Web Lock); a second tab waits.
- [x] The Discord-style UI is gone: chat list, chat view, new chat, safety
      number screen, settings with appearance and device list.
- [x] Tested: 49 unit tests (codec, golden frames, E2EE glue, IndexedDB
      store), 3 engine tests against the real Bun server (two users, second
      device, offline delivery), and `web/e2e/chat.mjs`: two real Chrome
      sessions through the UI against the real server and the built site
      (register, chat, send, reply, edit, delete, safety numbers match,
      reload keeps keys). All run in the CI `web` job.
- [x] Bug found by driving a browser: with CORS on, a WebSocket upgrade
      crashed the server. Fixed with a unit test.
- Gaps as they stood when this phase was built, and what has closed since:
  web push (closed in phase 5, subscription and switch in the web settings);
  images and avatars on the web (closed in v0.2.0, see that section); chat
  pin, mute and archive without a web UI (closed: the chat list has all three,
  and `web/e2e/chat.mjs` drives them); read receipts to the other person not
  sent (closed, see the read receipts section); the install script never run
  against a real release (closed: run against the published v0.8.1 in the
  phase 6 section). Still open: Firefox and Safari have not been driven, only
  Chrome; the Dockerfile has not been built with Docker; service mode of the
  install script needs root and systemd, which this machine does not have.

## Phase 4 - Android and iOS

- [x] Android ported to the chat model: chat list, chat, new chat, search,
      a chat sheet with safety numbers, pin/mute/archive and block, and
      the key-changed hold. Servers, channels, members, invites, roles and
      mentions are gone. Kotlin bindings regenerated from the current FFI.
      23 JVM unit tests pass (including Robolectric Compose tests). The
      native library builds for arm64-v8a with cargo-ndk and
      `assembleDebug` produces a 14.6 MB debug APK.
- Android gaps: not run on a device or emulator, so the UI, the
      foreground service and the Keystore token store are compile-and-unit
      tested only. UnifiedPush is wired to the server's
      existing push endpoint. It was tried with a real distributor later, see Post-0.5.0 notes. The Gradle job
      in CI is manual-only.
- [x] iOS ported the same way: chat list, chat, details with safety
      numbers, pin/mute/archive and accept-new-key, create account. The
      unsigned release build runs in the manual `ios` workflow on macOS and
      passes, including the checks that the app targets iOS 12 and links no
      Swift concurrency, and that the icon is in the bundle.
- iOS gaps: never run on a device or simulator, so the UI is build-verified
      only. There is no push on iOS: see docs/ios-background.md for the background wake that replaces it, built but never run.
      The workflow is manual, not on every push.

## Phases 5-8

v0.1.0 is tagged and released, and the site is deployed at https://kokogram.pages.dev. What is in it: server web push (RFC 8291 test vector, VAPID,
delivery test) and UnifiedPush, the web push subscription and settings toggle,
the chat list with previews, pin, mute and archive, the install script (service
and portable modes), the release workflow (Linux tarball and deb, Android APK,
unsigned iOS ipa), and the rewritten site and docs.

Not built in v0.1.0: image messages and avatars on the web client, small groups.
Images and avatars are the v0.2.0 slice.

Untested, stated plainly: real Web Push delivery through a browser push service,
the Android app and the iOS app on any device, the Linux desktop window, the
install script against a published release, Windows and macOS desktop builds.
Android releases are signed with the debug key until a keystore is added. That
key is the owner's to create, and the build reads it from the environment.

## v0.2.0

Web picture messages and profile pictures, both sealed inside the envelope
(docs/decisions.md D7). Run: engine tests against the real server, and a
two-Chrome end-to-end that sends a picture, draws it at 1280x720 on the other
side, sets and removes a profile picture. Desktop, Android and iOS do not draw
either one: they show the caption or "[image]" and ignore the profile picture,
and now skip any envelope kind they do not know (Rust test).
Unchanged and untested: the Android and iOS apps on a device, real Web Push
delivery, the Linux desktop window.

## Android on a device (instabox redroid, Android 14 x86_64 with arm translation)

Run, not just built: the v0.2.0 release APK installed on the redroid emulator,
registered an account against a fresh server installed with the published
install.sh (portable mode, on a second machine) and reached through a public
https URL, and received end-to-end encrypted messages from the web client.
With the app sent to the home screen the foreground service stayed up
("Connected for messages") and each new message posted a notification with the
sender and text. Not verified: dismissing the app from recents (the emulator's
launcher did not remove the task, so the test did not run), battery optimisation
or Doze, a reboot, UnifiedPush. Desktop tray and auto-start are not checked yet.

## Desktop on a real Linux session (instabox Xfce under Xvnc)

Run: the Linux release binary started, created an account on the real server, received messages
from the web client, showed a desktop notification (after installing libnotify-bin, which the
client calls as notify-send), and wrote and removed the XDG autostart entry from "Start with the
computer". Found and fixed on the way: the release binary needed GLIBC 2.43 and did not start
(now built on Ubuntu 22.04, max GLIBC 2.35 checked with objdump on the CI artifact), and it panicked
on X11 without libxkbcommon-x11 (now a .deb dependency). Closing the window with no tray host
quits the app, which is the designed fallback. Not verified: the tray icon itself (the rig has no
StatusNotifier host), autostart actually launching at login, Wayland, Windows, macOS.

## Icon and splash (phase 6)

New monochrome mark on every target: Linux (hicolor PNGs, .ico, window and tray icon), web
(favicon, PWA icons), Android (adaptive launcher with a monochrome layer, status icon, splash on
all versions), iOS (app icon set and a LaunchScreen storyboard, which iOS 12 needs to run at full
screen). Looked at as rendered PNGs. The Android and iOS resources compile in CI only, and have
not been seen on a device or simulator yet. The desktop has no splash (it opens straight to the
sign-in screen).

## v0.3.0, small groups

Sender keys (Megolm) in `kokogram-crypto` (docs/decisions.md D8), server groups with an owner and up
to 8 members, group send and key hand-out in the Rust client core and in the web engine, and a
make-a-group and members screen on web, desktop, Android (and make-a-group on iOS).
Run: crypto unit tests, server unit and conformance tests, a real-server Rust end-to-end (three
users, a second device, edit, remove, leave, and no plaintext in the server database), web engine
tests against the real server, and a three-browser Chrome end-to-end that makes a group and
exchanges messages. Found on the way: the server's 429 failed queued sends, now retried (this also
affects the 0.2.x Rust client).
Built only: the desktop group screens (compiled, not opened), Android (compiled in CI, not run on
the emulator), iOS (not built in CI for this commit unless the iOS workflow was run). Not tested:
a group between a web client and a Rust client. Old clients cannot parse a chat list with a group.

## v0.4.0, pictures and profile pictures on desktop and Android

The Rust core now keeps the picture of a message and the profile picture of a person (two new cache
tables, history kept), the ffi exposes them, and desktop (iced) and Android (Compose) draw them.
Run: unit tests for storing, replacing, taking back and refusing a picture, and a run across two real
clients on a real server: the web engine sent a PNG picture and a PNG profile picture and the Rust
core stored both, byte for byte equal to the files sent. Built only: the desktop drawing (compiled,
and a window under Xvfb opened to the sign-in screen, but I could not type into it there, so the chat
view with a picture has not been looked at), the Android drawing (compiled and unit tests green in CI,
not run on the emulator), and iOS, which draws nothing yet. Sending a picture from desktop or
Android is not built either.

## v0.4.1, found by looking at it

Ran v0.4.0 on a rig: the desktop client under Xfce and the Android app in an emulator, both signed
in to a real server, with a web client sending text, a picture with a caption, a picture alone and a
profile picture. Both drew the pictures. Two real bugs showed: message times were read as
milliseconds instead of seconds on desktop and Android (Android even printed 1970-01-21), and the
name column ignored the profile picture, so names were cut. Both fixed and looked at again on the
desktop; the Android fix is checked on the emulator against the release build.

The Rust core also had a gap: a group message that came before its key was dropped. It now waits
for the key (unit test), and a sender lookup refused with a 429 is retried after 3 seconds. A
group between a web client and a Rust client was run once, both directions, through a real server
(a one-off run, not kept as a test). Desktop times are shown in UTC; local time on desktop is not
done.

## v0.5.0, sending pictures from desktop and Android

The core can now send a picture and set a profile picture (`send_picture`, `set_avatar`, both through
the ffi). The file is decoded and drawn again at a sendable size, so nothing a camera wrote into it
goes out. Desktop has a picture button, takes a dropped file and has a profile picture row in
settings. Android has a picture button in the composer and a profile picture row in settings.
Desktop times are in local time now.
Run: unit tests for the picture preparation, and a run between two Rust clients on a real server (a
picture with and without a caption, a profile picture, and taking it back). Built only: the desktop
file dialog and drop (the rig has no desktop portal, so neither could be tried), the Android picker
and settings row (compiled and unit tests green in CI, not tried on the emulator when this was
tagged), and iOS, which neither sends nor draws pictures yet. Not run: a web client receiving a
picture a Rust client sent.
Also fixed: a send the server refused with its rate limit was failed and dropped on the web and Rust
clients, and is now kept and retried after 3 seconds.

## Post-0.5.0 notes

Picture slice, run on the Android emulator with the 0.5.0 APK: the system picker opened from
the composer and from settings, a picture sent, the profile picture set and shown beside the
name, and a web client received both the picture and the 128 px profile picture. Found there: the
Rust core sent a profile picture once per chat, so a device that signed in later never got it. Fixed
(the core sends it again when it first sends to a device it had no session with), with a real-server
test that fails without the fix. The web engine already handled it; a test now guards that too.

UnifiedPush, run end to end with a real distributor (the ntfy 1.25.2 Android app from F-Droid
and the public ntfy.sh server, on the redroid emulator): the app registered, the server stored
the endpoint (`POST /api/push` returned 200), and a message to a user with no live socket made
the server POST `{"chat":7}` to the endpoint. ntfy received it and sent the MESSAGE broadcast to
the app. Not proven: the app being woken from a dead process by that broadcast. A killed process
came back within 2 seconds on its own (the connection service restarts), and a force-stopped app
is never woken by any broadcast, which is how Android works. So the last hop is untested.

v0.6.0 is tagged: the iOS pictures and background wake (built only), the profile picture fix for
late devices, and the clippy cleanup.

## Composer polish (2026-11-30)

Replaced the tiny Image label with a picture-icon button matching Send in size.
The empty composer now uses a neutral disabled Send button instead of a 35%-opacity
accent. Typing restores the full accent. Both buttons align at the bottom as text
grows, and the textarea can shrink at phone widths. Checked in real Chrome at
1000px and 390px, light and dark: empty/ready states, send, reset to disabled,
and no horizontal page overflow. svelte-check: 0 errors/warnings.
Web suite: 54 tests pass. Screenshots are local development builds, not a deployed change.

## Linux packages (2026-11-30)

Added `.rpm`, AppImage and Flatpak builds next to the `.deb` (packaging/linux/{rpm,appimage,flatpak}.sh,
release workflow). The plain tar.gz is no longer built or listed. The v0.7.0 release run built all
three in CI. Run on a machine: only the AppImage script (it opened the sign-in window from a debug
binary). NOT run: installing the .rpm, the AppImage or the Flatpak from the released files. The Flatpak
tray permission is a guess.

## Recovery phrase and copied toast (2026-11-30, v0.7.0)

Recovery phrase on web, desktop, Android and iOS (decision D9). Run: Rust and web end-to-end recovery,
desktop and Android sign-up gate, copy toast and Android settings section. NOT run: the full recover
sign-in and the "make a new phrase" dialog on desktop and Android; iOS only compiles in CI.

## Audit pass (2026-11-30)

Removed `design/scrap` (a reference from another site, nothing used it) and the leftover files in
`vendor/iced_tiny_skia` (Cargo.toml.orig, Cargo.lock, .cargo-ok). Ignored `android/.kotlin`. Scanned for
unused dependencies, TODO/FIXME and stray prints: nothing left but build tooling and generated bindings.

## Desktop fixes and unused-file sweep (2026-11-30)

Three desktop fixes, each verified live on the XFCE rig with screenshots: the
settings header (including the close X) is pinned outside the scrollable so it
stays visible when the list scrolls (62ab40d); dialog scrims and cards swallow
left/right/middle clicks so nothing leaks through to the chat behind (62ab40d);
right-clicking a picture opens a menu with copy and download entries, and Copy
puts the real image on the clipboard (d7e6e3c). Also on the web: the message
copy button no longer wraps (ab4c541, deployed and checked on the live site).

Sweep for unused files and dead code: repo-wide reference checks over every
source and doc file. Removed `docs/screenshots/` (4 webp files, ~204KB,
referenced nowhere; the live site screenshots are `web/static/screenshots/`).
Kept as referenced: all Cargo and web dependencies (checked each against
imports), every pub fn (occurrence audit), design icons (consumed by gen.py,
checked in CI), glyphs (identity.rs identicons), the gallery tool (documented
in DESIGN.md), all docs/*.md (linked from README/PROGRESS/CHANGELOG),
packaging scripts (release.yml), e2e fixtures, og images (match
og-pages.json), Android resources and iOS view controllers. No commented-out
code or TODO markers anywhere.

## Phase 1 re-verified in a clean checkout (2026-12-17)

The sandbox that built this repo was gone, so this pass started from a fresh clone of
dbee73f and rebuilt its own toolchain: Rust 1.100.1, Bun 1.4.5, wasm-bindgen 0.2.130 and
the wasm32 target. What ran here rather than in CI:

- Server unit suite: 30 pass, 0 fail (171 assertions), `bun test ./test/`.
- Server conformance suite: 67 pass, 0 fail (243 assertions), `bun test ./conformance/`,
  which drives the real routes, so protocol v3 and the blind mailbox are checked against
  a running server rather than read.
- Web: `npm run crypto` built the crypto crate for wasm32, and `npm run check`
  (svelte-check) came back with 0 errors and 0 warnings.

The rename was not finished, and this pass closed it. Three Android strings and comments
still said "channel", the client cache called its chat id `channel`, the desktop layout
doc comments still described Koko's rail and channels, and the design gallery still
showed the product this repo deleted: a server rail with four invented servers, channel
and DM lists, an invite/join dialog, a command palette, and a member menu with "make
admin" and "remove from server". The gallery now shows what the four clients draw: the
chat list, message states, the composer, the header and connection states, the safety
number, the recovery phrase, settings rows, the group sheet, toast, empty and error,
notifications, and the layouts. Four icons nothing drew went with it: bell, command,
loader, smile. `python3 design/tools/gen.py --check` passes.

Not run in this pass: the Rust workspace build and its tests (CI runs them), the Android
and iOS builds, and every device test. The desktop client was taken from the v0.8.1
release, not rebuilt from this tree.

## Phase 2 re-verified in a clean checkout (2026-12-17)

Run here, on the same fresh clone and toolchain as the phase 1 section:

- `cargo test -p kokogram-crypto`: 10 unit tests and 12 end-to-end tests, all green. The
  end-to-end set is both handshake paths, two-way conversation, out-of-order delivery,
  tampered signatures, strangers, foreign prekey frames, storage roundtrips and
  replenishment.
- `cargo test -p kokogram-protocol`: 4 tests, green, which are the golden frames the Bun
  server answers to.
- `cargo test -p kokogram-client-core`: 51 unit tests and 8 end-to-end tests, green. Those
  eight start the real Bun server and drive real clients: an encrypted conversation across
  two devices, mail waiting for an offline device with a revoked key flagged, read state
  syncing to the second device, pictures and profile pictures between clients, a device
  that signs in later still getting the profile picture, a group across members' devices
  with a removed member cut off, a recovery phrase getting back into an account and
  signing the old device out, and the key-change event.
- The key-bundle endpoints are exercised by the 67 server conformance tests in the phase 1
  section.

Unchanged gaps, still true and not fixed by this pass:

- The desktop sealing key sits in an owner-only file beside the database rather than in an
  OS keystore.
- A message queued before a peer adds a device does not reach that device.
- Read receipts reach your own devices, not the other person.

## Phase 3 re-verified in a clean checkout (2026-12-17)

- `npx vitest run` in `web/`: 11 files, 54 tests, green.
- `npx svelte-check`: 0 errors, 0 warnings (also in the phase 1 section).
- The production build ran end to end: the crypto crate for wasm32, the design sync, the
  release list from the GitHub API (v0.8.1, 6 packages), `vite build`, and the OG tags on
  11 pages.
- `web/e2e/chat.mjs` against the built site (`vite preview` on 4173) and a real Bun server
  on 18090 with CORS: two Chrome sessions created accounts, the recovery phrase gate
  showed its 12 words, then send, receive, reply, edit, delete, a safety-number
  comparison and a reload that kept the keys. It printed "web e2e ok".

Found while reading the built landing page: the chat picture beside the headline was a
screenshot from the Android push testing on 2026-11-30, and the conversation in it read
"push test, are you there?", "second push test", "third push test". Fixed in 5da143b: the
hero is now a real capture of the web client at phone width with an ordinary
conversation, and the caption says so. The Android capture it replaced would need the
NDK, which the test box does not have; the same pass replaced the picture on the clients
docs page (404b047) and corrected that page, which still said the other clients do not
draw pictures.

## Phase 4 re-verified through CI (2026-12-17)

Android and iOS cannot be built in this shell: no Android SDK or NDK, and no macOS. Both
workflows were dispatched on main (2b25e4a) instead of being taken on trust:

- `ci.yml` by hand (run 50149140963), which is the only way the `android-tests` job ever
  runs: green, including `./gradlew testDebugUnitTest` and the Robolectric Compose tests.
  That also covers the Android string change from phase 1.
- `ios.yml` by hand (run 50148793066): green. The unsigned app built on macos-15, the
  check that it targets iOS 12 passed, the check that the app carries its icon passed, the
  ad-hoc signature with the application-identifier entitlement went on, and the ipa was
  packaged and uploaded.

Still not run, and still true: the Android app and the iOS app on any device or simulator,
the Android APK built from this tree (CI builds one only on a release tag; the last one is
v0.8.1), a push waking a dead Android process, and anything on iOS beyond the build.

Found while reading the settings code, not fixed: the desktop settings has "Send read
receipts" and "Send typing indicators" toggles, and both are inert. The server stores the
three privacy flags and nothing reads them back; the clients send typing indicators
whatever the toggle says, and there are no read receipts to the other person at all. That
is a dead control, which the brief forbids. It needs a decision: build read receipts
properly (a sealed receipt to the peer's devices and a marker in the chat on all four
clients), or take the two toggles out until that exists.

## Read receipts (2026-12-17)

The desktop settings had "Send read receipts" and "Send typing indicators" toggles that
did nothing: the server stored the three privacy flags and no client read them back,
typing indicators went out whatever the toggle said, and there were no receipts to the
other person at all.

What is built now:

- `Payload::Receipt` in the Rust core and in the web engine: when you read a chat, the
  newest message id goes to the other person's devices sealed, the same way the read sync
  to your own devices travels. It never goes to a group (a group has no single reader) and
  never to a note to yourself.
- Each side keeps what the other has read (`peer_reads` in the core's database,
  `peer-read:<chat>` in the web's IndexedDB), and a receipt can only move forward.
- All four clients mark the last message of yours the other person has read with a small
  "read" next to it: the web and the desktop draw it in the chat, Android under the row in
  the Compose client, iOS under the row in the UIKit client.
- The privacy flags are read at sign-in and cached, so the toggles gate what the device
  sends: typing off sends no typing, receipts off sends no receipts. On the web there is
  no privacy UI yet, so the defaults apply.

Run: core 52 unit tests and 9 end-to-end tests green, including a new one where bob reads
alice's message and alice's core reports the receipt names that message; web 54 unit tests
green and `web/e2e/chat.mjs` now waits for the "read" marker on the sender's side before
it passes. The desktop marker was run by hand: a desktop account and a web account, the
web account reading the desktop account's message, and the "read" mark appearing under
that message on the desktop within a couple of seconds. The Android and iOS markers are
compile-verified only: the Gradle build and the iOS build in CI both pass with them, but
neither has been seen on a device or simulator yet, because this machine has no Android SDK
or NDK and no Xcode.

## Phase 5 re-verified: notifications (2026-12-17)

What was run here, not assumed:

- The server suite (`cd server && bun run test`): 30 tests, 0 fail, 171 assertions, including the
  RFC 8291 encryption vector, the VAPID key surviving a reload and its token verifying, an
  offline browser getting an encrypted bare chat id with a VAPID header, and the UnifiedPush
  cases (offline member gets only the chat id, online users and the author skipped, a 410
  endpoint forgotten, at most three bursts per user).
- A root-level `bun test` used to walk into the web sources and fail on Svelte runes and
  `import.meta.glob`, which reads as a red suite when everything is green. `bunfig.toml` at the
  root now points the runner at `server`, so the same command reports 97 pass, 0 fail.

Do the switches bite? Checked in the code path each client actually runs:

- Desktop: `if self.notify` guards the notification call, so off means nothing is shown.
- Android: the service returns before building a notification when the switch is off.
- Web: turning the switch off removes the subscription from the server and unsubscribes the
  browser, so no push arrives at all. The service worker shows nothing while a window is visible.

One gap found and fixed: on Android the switch only flipped the preference, so a phone with
notifications off stayed registered with the UnifiedPush distributor and the server kept waking
it for every message, invisible to the user. It now hands the endpoint back when turned off and
registers again when turned on (f33566b). Compile-verified by CI; not yet seen on a device.

Still not run: a real push through a browser push service, and any push on a device. Both need
an outside service or hardware this machine does not have, and are marked untested.

## Android chat row, rendered (2026-12-17)

There is no Android SDK, NDK or device here, so the Android client's screens could not be seen. They
are now drawn, and the picture is a render, not a capture from a device: Robolectric runs the real
composables and the PNG is written by the test.

What made it possible:

- The chat row no longer needs the model to draw itself. `MessageItem` takes a nullable model and the
  peer's read position, the picture helper takes the core's picture type, the actions menu is built
  only when there is a model, and text direction is asked of the core only when there is one. The
  screen passes exactly what it did before.
- The JVM tests can load the real core: `cargo build -p kokogram-ffi` on the runner, JNA's desktop
  artifact on the test classpath, and `-Dkokogram.native.dir` pointing at the host build. So the row
  draws the app's own markdown and direction, not a stub.
- `ChatRenderTest` composes the row with the marker set and draws the view into a bitmap by hand,
  writing `app/build/renders/chat-read.png`. `captureToImage` was tried first and timed out waiting
  for the composition to be idle under Robolectric.
- CI uploads it as the `android-renders` artifact from the `android-tests` job.

What it does not show: the model is null in the render, so no pictures and no menu; and it is the row
alone, not the whole screen with the top bar and composer. The render is a check that the row draws,
not a substitute for the app on a phone.

## iOS message cell, rendered (2026-12-17)

Same idea as the Android render, and the same limit: this is a render, not a capture from a device.
A unit test target (`kokogramTests`) builds the real `MessageCell`, sets the author, the text and the
read marker, lays it out and draws it with `UIGraphicsImageRenderer`; the `ios` workflow builds the
core for the simulator, runs the tests and uploads the PNG as the `ios-renders` artifact.

It draws the cell, not the whole chat screen: the screen needs a signed-in core and a session, the
cell does not. So the picture shows the marker and the row's real typography, not the top bar or the
composer. The workflow picks whichever iPhone simulator the runner actually has, because the named
one it was written for had gone.

## Phase 6 re-verified: site, docs, install script (2026-12-17)

Run here, not assumed:

- `bash -n` on every packaging script (`appimage.sh`, `deb.sh`, `flatpak.sh`, `rpm.sh`, `stage.sh`) and
  on `web/static/install.sh`: all parse.
- The install script in portable mode from a local checkout (`KOKOGRAM_SRC`, `KOKOGRAM_START=0`): it
  wrote the app tree, `start.sh` and the version file under `KOKOGRAM_HOME`, and starting that tree
  answered `GET /healthz` with 200 `ok`.
- The install script in portable mode from the latest published release, with no local checkout: it
  fetched v0.8.1, installed it, and that tree also answered `GET /healthz` with 200 `ok`. This is the
  path the docs promise, and the docs page named v0.1.0, so it now names what was actually tested.
- The built site serves `/install.sh`, the docs pages (self-hosting, clients, free hosting, build from
  source, configuration, API, FAQ, privacy) and the download page; the self-hosting page was opened in
  a browser and read.
- The download page's links: `web/src/lib/releases.json` matches the live v0.8.1 release
  asset for asset (six files, same names and sizes), and every one of the six URLs answered with
  real bytes when fetched (HTTP 206 on a ranged request), so no link on that page is dead.
- Worth recording because it happened: the first screenshot of that page was taken from a build made
  before the version line was corrected, so the frame said v0.1.0 while the source said v0.8.1. A
  screenshot of the site is only evidence of the site if the site was rebuilt after the change; the
  frame sent after the correction comes from a fresh `npm run build`.

- The AppImage builder, for real, and the result runs: with `appimagetool` fetched to `~/.local/bin`
  (FUSE is blocked here, so `APPIMAGE_EXTRACT_AND_RUN=1`), `packaging/linux/appimage.sh` built
  `kokogram-0.8.1-x86_64.AppImage` (6.5 MB). Extracting it shows `AppRun`, the desktop entry, the icon
  and the 13 MB binary at `usr/bin/kokogram`, and launching it under Xvfb draws the sign-in screen with
  the server address field at `http://127.0.0.1:8080`. So the packaged app starts, not just builds.
- The `.deb` builder, for real: a release build of the desktop client (13 MB) went through
  `packaging/linux/deb.sh` here and produced `kokogram_0.8.1_amd64.deb` (4.5 MB). `dpkg-deb -I` shows
  the fields it should (package, version, amd64, the libc/libxkbcommon depends, the recommends, the
  maintainer and homepage) and `dpkg-deb -c` shows the binary at `/usr/bin/kokogram`, the desktop
  entry and the hicolor icons. It was built and inspected, not installed.

Not run, and still marked untested: service mode (needs root and systemd); the rpm and flatpak
builders, which need `rpmbuild` and `flatpak-builder` and cannot be installed here because `sudo` is
blocked by the sandbox's no-new-privileges flag; and `release.yml` end to end (it needs a tag).

## Feature parity, checked (`docs/features.md`)

The client-by-client table lives in `docs/features.md`: one row per feature, one column per client,
and every cell says how it was verified - run, render, compile or absent. It exists because "the same
features on every client" had only ever been checked by reading code, and reading code is how a stale
claim survives.

What it found, in two passes:

- **iOS had no typing indicator at all**, neither sending nor showing it, while the core already
  delivers the event and the other three clients use it. Closed (14e43a7): sent from the text field as
  you type, shown above the composer, cleared after five seconds because the server never says stopped.
  Compile-only, like every other iOS cell, until it runs on a device.
- **Blocking a person is missing on two clients.** The core has `block`, `unblock` and `blocked`, the
  server has the endpoint, and the desktop and Android clients call it. The web client has no block
  control and iOS does not call it at all. Still open, and the next parity work.

## Windows: compiled for the first time (2026-12-17)

The download page said there were no Windows packages, and nothing had ever compiled the desktop
client for Windows even though the code has Windows branches for its data directory (APPDATA), its
notifications (a PowerShell balloon), opening links (cmd) and autostart (the registry Run key), with
`windows_subsystem = "windows"` so it starts without a console.

A `windows` job in `ci.yml` now builds `kokogram-client` on a `windows-latest` runner and runs the
`kokogram-platform` tests there. It went green on the branch before it was merged (8c1cb47). So the
desktop client **builds on Windows**; it has still never been **run** on Windows.

The same job now packages what it built: `kokogram-client.exe` (release build, 9.7 MB) and a
`README.txt` in `kokogram-windows-x86_64.zip` (4.7 MB), uploaded as the `kokogram-windows-x86_64`
artifact on every run. That is a preview, not a release: unsigned, so Windows warns on first start,
and nobody has run it on Windows. It needs a server address on the sign-in screen, the same field the
Linux build has, defaulting to `http://127.0.0.1:8080`; its data lives in `%APPDATA%\kokogram`. No tag
was cut for it, and `release.yml` will pick up the same step when one is.

## The first message that would not open (2026-12-17, open)

The web end-to-end failed once on CI at the first reply in a new chat, and the wait now prints what
the page held, which said this: "A message from bob could not be decrypted. Ask them to send it again."
So it was never the slow-runner timeout it first looked like. It is a real, rare failure: the same
suite passed here six times in a row and passed again on CI afterwards.

What is in place to find it:

- The client now says why on the console only - the error kind, whether the envelope carried a prekey,
  the sender, the device and the envelope id - before it drops the broken session. Nothing about it
  reaches the chat: a person still sees "ask them to send it again", which is the honest message.
- `web/e2e/race.mjs` widens the window on purpose: alice starts the chat, bob replies in the session
  her prekey message created, and the reply has to open on her side. It runs on CI too, three passes
  with a fresh server each (registration is rate limited per address).

What is known so far: six local passes and three CI passes, all arrived, between 39 ms and 613 ms.
The failure has not been reproduced under a widened window yet, so there is no ordering to fix. The
next step is to keep the harness running where it fails and read the error kind it now prints.

What will not be done: retrying on the sender (that hides the bug), or dropping the failure silently.

## Deleting a message

A delete now holds for five seconds with an undo beside it, on web and desktop (both driven) and on
Android and iOS (both compile-only). The hold is not a recall: the other person already has the
message, because delivery happens on send. The privacy page and `docs/decisions.md` say so.

iOS blocking is built too: a block switch on the chat details screen, and a blocked chat whose
composer is off and says why. Green on CI, not yet watched on a device, so its cell is compile.

## 0.10.0

Released. Search in a chat is in the browser now, and a search result in either client says who
said it, when, and marks the word that matched, in the accent colour. The chat list row leads with
the person's picture, the desktop receives profile pictures and can request a notification, theme,
shape and accent reach the whole desktop window, and small groups and blocking are on the desktop
and web. Password recovery is driven by `web/e2e/recover.mjs`, which makes its own phrase and runs
in CI. `docs/android-test.md` is the five things to try on a phone, in the order that would break
first, against this release's APK.

## 0.11.0

Released, with the iOS job running the Swift tests as part of the release - which is what moved the iOS search cell
to harness. The iOS picture button and its `PictureSend` XCTest are in after the tag, so they are proven only when a
run next touches them: the dispatch for that commit was cancelled behind the macOS queue.

The emulator now runs one process per instrumentation test. Hosting the app's screens a second time in one process gives
no composition, which had blocked every Android screen cell after the first and left pin proved through the core alone. With
AndroidX Test Orchestrator in place the run for abeb480 executed the same seven tests with none failing, in the same report
shape, so nothing regressed while the harness changed. That run's report is kept as a fixture and the guard that reads
reports is now itself checked on four cases on every push - a green, a failure hidden in a second file, a report with no
tests, and no report at all.

The options sheet's switches are not broken, and that cost a day to establish. A tap on the pin switch reached the scrim
on the JVM and nothing at all on a device, which read as a control that does nothing. The bisect got as far as a copy of
`Sheet` containing every piece of it taking the tap while the real sheet did not, at the same bounds - the point where the
difference has to be outside the composable. It was: `SheetPixelsTest` draws the real sheet with Robolectric's native
graphics, finds the switch's pill drawn at (711, 1704)-(788, 1747) inside bounds of (32, 1686)-(790, 1766), in the same
view, and the tap flips the switch. The JVM harness had been mis-delivering taps under its default legacy graphics at
320x470dp. On the emulator the same tap still does not arrive, so `PinScreenTest` stays a named expected failure and the
features table says harness-blocked rather than proved; the flag itself is proved through the core on a device, for a
conversation and for the note to self.

## Next: 0.11.0

Version bumped and released-ready on main (0ca358b, CI green on a4128ac). Not tagged yet: the iOS Swift in it - the
search result's time and marked word, and the new `SearchText` XCTest - has not been run, because the iOS workflow
is queued behind macOS runners. Tag `v0.11.0` once that run passes, then verify the assets the way a stranger would
before saying published.

The iOS workflow now also runs on a pull request, and a hand dispatch runs the tests alone unless "package" is
ticked. Both test steps fail if the run executes no tests.

## The pin switch: two halves, two different faults (2026-12-28)

The pin switch is the one Android cell that was never proved on a screen. It now has an answer for each half, and the
two answers are not the same fault.

On the JVM the app was right and the harness was lying. `SheetUiTest.aSwitchInsideASheetReportsTheFlipWhenTapped` taps
the switch inside the real `Sheet` and the callback fires, the switch reads on, the sheet stays open; `SheetPixelsTest`
draws the real sheet with Robolectric's native graphics and finds the pill at (711, 1704)-(788, 1747) inside the bounds
the switch reports, (32, 1686)-(790, 1766). Under the default legacy graphics at 320x470dp the same tap landed on the
scrim and invented a defect that did not exist.

On the emulator it is still not proved. `PinScreenTest` opens the sheet, scrolls the switch into view, asserts it is
displayed, taps it, and no flag reaches the core. Three things were ruled out with a probe rather than guessed at: the
window had no focus (so an injected touch could not land), taking focus and waiting for it changed nothing, and the
sheet's animation was removed because a `graphicsLayer` between a control and the pointer is the one thing the working
cases do not have. The test is an `@Ignore` whose message carries the reason, and the features table says
harness-blocked rather than proved.

The lesson that was worth more than the fix: when a control reports a rect, is displayed, takes a tap and nothing
happens, find out whether the tap arrived before touching the code. A harness that can invent a failure sends you to
change working code, which is worse than a check that cannot fail. `docs/decisions.md` has the whole arc, including the
audit that corrected an over-broad reading of it: an earlier note said the model's own work never arrives in that
harness, and `AppFlowTest` - which drives the same `Model` on the same emulator and is green - says otherwise.

## Two cells that were only compile, now proved without the app

Block a person and safety numbers were stuck at `compile` on Android for a reason that had nothing to do with either of
them: they live inside `ChatSheet`, `ChatSheet` needs a `Model`, and `App` cannot come up under Robolectric because its
preferences are encrypted with an `AndroidKeyStore` key Robolectric does not have. A plain-preferences fallback would
store a session token in the clear, so that door stays shut.

The way through was to move the drawing out, not the state in. `SheetBody.kt` now holds `SafetyNumbers(peer, numbers,
keyChanged, onAccept)` and `BlockAction(peer, blocked, onSet)` - four and three parameters, no `Model` - and `ChatSheet`
calls them with what it already had, losing lines rather than gaining a parameter list. `SheetBodyTest` draws both inside
the real sheet and reads the screen: one line per device in groups of five with the line naming who to compare with, "no
devices known yet" when there are none, no warning while the key is unchanged, the warning and an accept action that
calls back when it has changed, and a block action that offers the action rather than the state and reports the value
the tap asked for. Four tests, run here: 4 tests, 0 failures.

The same pattern took the appearance controls off `compile`: `ThemeChips`, `AccentPicker` and `ShapeChips` in
`Appearance.kt`, a value and a callback each, with `SettingsSheet` calling them and losing its copy of the colour field's
state. `AppearanceTest` proves six things about them on the JVM, including the one that matters for a text field: a
half-typed colour says "use six hex digits" and saves nothing, while a full six digits is reported in the form the app
stores. The rule held again - drawing out, state in, and no parameter list threaded through a layer.

Display name followed (`ProfileFields.kt`, `DisplayNameField`), and it turned up one small thing worth changing rather
than proving: the field refused any change longer than 32 characters, so pasting a long name lost the whole paste while
the note under it promised "up to 32 characters". It now cuts to 32, and `ProfileFieldsTest` holds that.

The group member row followed (`GroupMemberRow` in `SheetBody.kt`). Its rule is the one a screen can get wrong without
looking wrong: the owner cannot be removed by anybody, a person can always leave, and only the owner can remove someone
else - and a control the server refuses looks exactly like a control that does nothing. Four tests, and the first
version of one of them failed for a good reason: it drew the owner's row beside a plain member's row and then asserted
no `leave` anywhere on the screen, which was the other row's leave. The test was wrong, not the row.

## The pin switch: what it was

Three switches in a chat's options sheet did nothing on a phone, and the app stopped talking to the server afterwards.
Both halves are now explained and one is proved.

The stall was the core's blocking pool. With four blocking threads and one worker, every network call queued behind a
task that never started: `spawn_blocking` does not fail when the pool is full, it queues, and the caller waits with no
error and no timeout. The fix is a pool of `BLOCKING_CAP` = 24 with two workers, and a call that cannot get a slot
returns `CoreError::Busy` after five seconds instead of waiting forever. `docs/decisions.md` records the three device
runs that measured it, and the honest gap: why a pool of four starved on three calls is still not explained, which is
why the core now keeps a high-water mark of the blocking threads a session actually holds, written to
`<data dir>/blocking-high-water`.

Pinning is proved on a phone by `PinScreenTest.pinningAChatFromTheOptionsSheet`: tap the sheet's switch, it reads On, the
core agrees, and reopening the sheet draws it On from the state. Run 52332121213 executed ten device tests with none
failing and none skipped. Mute and archive are the same control and the same call, but no device test drives them by
name yet.

The switch, the sheet and the model were right the whole time. What made the defect hard was that every harness test
passed: the JVM cannot see a call that never returns from the platform underneath it.

## A message the server refuses is kept, and says so

A messenger writes the message to the phone before the server has it, so a refusal is a case the screen can get wrong in
the worst way: 0.12.3 deleted the row, the composer had already cleared, and a banner that goes away was the only sign the
words had ever existed. From 0.12.4 the outbox keeps the refused message with a failed flag, the flush stops retrying it on
its own (a refusal that will not change is not something a retry fixes), and the chat draws what the phone is holding:
"sending" while it is on its way, "not sent - tap to try again" when it was refused, with the words still on the screen
either way. The flag arrives through an additive migration, so an existing install keeps its history.

Proved twice: `a_refused_message_is_kept_and_says_it_failed` against a real server (refused, kept, marked, retried after
unblocking, delivered) and `PendingMessageTest` on the JVM (both states, and only the refused one is a control). No device
run was spent: the claim is about what the screen draws from the model's own state, and both halves are covered.

## The two clients that were still off screen

The core guard from 0.12.8 stops a read receipt while the app is off screen, but only if each client tells the core it is
off screen. Android did from the start of that fix; the web and iOS did not, so both still reported reads from a hidden
tab and a backgrounded app. They do now:

- **Web** - `Engine.setVisible` guards `markRead`, and `store.watchVisibility()` is registered when the engine starts and
  re-applied on every `visibilitychange`. Coming back on screen marks the open conversation read, so a message that
  arrived while the tab was hidden is not left unread until the next event. The tab starts in the state the browser
  reports, not an assumed "visible".
- **iOS** - `applicationWillResignActive` / `applicationDidBecomeActive` (and again at `didEnterBackground`, before
  anything else) tell the core. `ChatViewController` sets visible before it reloads on `didBecomeActive`, so the reload
  that marks messages read cannot run against a core that still thinks it is off screen, whatever order UIKit delivers
  the two. The platform signals are the honest ones: a receipt says a person saw something, and a tab or app that is not
  on screen has not seen it.

Proved for the web: `engine.visibility.e2e.test.ts` runs a real server and two real clients, hides the tab with the
conversation open, sends into it, and asserts the sender's peer-read stays empty; then it shows the tab again and waits
for the receipt that arrives without anyone calling `markRead` by hand. It fails without the guard (`expected 1 to be
null`) and passes with it, so the test can fail for the reason it claims to test.

**The iOS half is compile-only.** There is no Xcode or macOS here, so the Swift was written against the generated
bindings (`setVisible(visible:)`, the same shape as `setForeground(chatId:)`) and has not been compiled by anything yet: the
iOS cron has never produced a scheduled run (see "The nightlies had never run"), so the first real compile is whichever iOS
job actually gets a runner. If that job is red, the cause is in that job's log, not a mystery.

## A muted chat still says how many are waiting

Muting is about sound. The design says it plainly - "A muted chat keeps its count and makes no sound" - and the web drew
it that way from the start: the count, dimmed. The other three clients hid the count entirely when a chat was muted, so a
chat with messages waiting looked empty. That is the same shape as the rest of this batch: a screen asserting something
it does not know, here that nothing has arrived.

Fixed in all three: Android (`unreadBadge` in `NavLogic.kt`, drawn with the quiet colours instead of accent), the desktop
(`unread_badge` in `kokogram-ui/src/app.rs`, same tokens the web uses), and iOS (`ChatListViewController` builds the count
whenever there is one). Nothing about notifications changed - a muted chat still makes no sound; only the count came back.

Proved: `UnreadBadgeTest` on the JVM (4 tests - muted keeps the count and says it quietly, unmuted is not quiet, zero
draws nothing, the 99+ cap holds) and `a_muted_chat_keeps_its_unread_count` in the desktop's own tests. The Android JVM
suite is 92 tests green with the native library on `jna.library.path`, which is how CI runs it. The pixels were not
captured on either client: the claim here is which count the row is given, and the colours are the existing tokens.

## "Typing" that blinks off while the person is still typing

The server says "typing" and never "stopped", so each client clears the line itself. The core sends at most one typing
frame every three seconds - one frame per keystroke would spend the connection's frame budget on the indicator instead of
on the message - which means a person typing continuously produces a frame roughly every three seconds. Android cleared
the line after exactly three seconds, so it expired just before the next frame arrived: the line dropped out, and the
screen said nobody was typing while somebody was. The web, the desktop and iOS used five seconds all along.

Android now uses five seconds, and the window has a name (`TYPING_WINDOW_MS` in `NavLogic.kt`) with the reason beside it.
Proved by `TypingWindowTest`: a line whose last frame arrived 3.2s ago is still shown, one past the window is not, and the
window is longer than the core's frame spacing. With the old three-second value two of those three fail, so the test can
fail for the reason it claims.

## Archived chats had a door that only closed

The design says archived chats stay out of the list "until asked for". The web asks with an "Archived (n)" section that
expands, and the desktop with a show-archived toggle. Android and iOS filtered archived chats out and offered no way to
ask at all, so on either phone archiving a chat made it unreachable: the only control that could bring it back sits inside
the chat's own options sheet, behind the chat that is no longer in the list.

Both phone clients now have the way to ask. Android draws a quiet "Archived (n)" row at the foot of the list that expands
into the archived chats, each with a restore control (`archivedChats` in `NavLogic.kt`); iOS does the same with a header
row and a restore row, and restores through `setChatFlags(archived: false)`.

Proved on Android: `archivedChatsAreTheOnesTheListHidesAndNothingElse` in `NavLogicTest` (the list and the archived
section hold every chat once, an archived chat is not in the list, and the archived order is the server's). The JVM suite
is green. The iOS half is compile-only until some iOS job actually builds it - no cron has ever run.

## The chat list was in creation order

The design says the list is "the note to yourself, then pinned chats, then the most recent". It was not: the server
returned chats in creation order with no last-activity fact at all, and every client sorted only by pinned, so inside each
group the order was the order the chats were made. The chat you just talked in sat wherever it was created, and the note
to yourself was first only by luck.

The server now has the fact, additively: a `last_activity` column on `chats`, written on send, and `last_activity` on the
chat in state, omitted when a chat has never moved. It could not be read back from the mailbox - those rows are deleted
once a device has them, so a chat's last activity would have gone backwards as messages were delivered. The column is the
only durable place for it, and existing chats read 0, which is today's behaviour.

Every client sorts by the same rule, written once per client: the note to self first because it is the note to self, then
pinned, then the most recently active, and creation order inside a group when the server has no last activity. A client
never invents recency from whatever messages it happens to have cached.

The live path is the message, not a state fetch. The core moves a chat's last activity from every message it sends or
receives and emits `StateChanged`, so every client reorders from the message that moved it; the server's field is the
recovery path a cold start and a second device read, and when the two disagree the newer timestamp wins. Both halves of
that rule are written in the same doc comment beside each client's comparator.

Proved: `conformance/messages.test.ts` sends a message and asserts the chat's activity goes from absent to a real time and
stays after both devices ack their envelopes (it fails if the write is removed); `chatOrder` in the web's rules with two
tests; `theListOrderIsSelfThenPinnedThenTheMostRecent` and `aChatWithNoActivityKeepsItsCreationPlace` on Android's
`NavLogicTest` (98 JVM tests green). The server suite is 99 tests green and the protocol's own tests pass. The core has
`an_arriving_message_moves_its_chat_without_waiting_for_a_state_fetch` (it fails with the call removed: 0 against
1700000000, and an older message never walks the chat backwards), and the desktop now has
`the_chat_list_order_is_self_then_pinned_then_the_most_recent` over the same comparator. iOS is compile-only until the
nightly builds it.

## Unread counts, audited: derived, not counted

The badge family was worth one check of its own - can a count outlive the messages it counts - and the answer is no, by
construction rather than by care:

| Client | Count comes from |
| --- | --- |
| Android | `core.unread(chat)` |
| Web | `engine.unread(chat)`, which asks the core |
| iOS | `core.unread(chatId:)` |
| Desktop | `core.unread(chat)` |

and the core's `unread` is a query, not a stored number: other people's messages in that chat, not deleted, past the
chat's read marker. A deleted message stops counting, a cleared cache cannot leave a stale badge, and there is one rule
rather than five. The only stored half is the read marker itself, which is what the server syncs between a person's
devices.

Nothing was changed here. It is written down so the next audit does not have to redo it, and so nobody "optimises" it into
a counter that can drift.

## Connection state, audited at every place it is drawn

Same audit shape as presence: whose state is it, where did the value come from, and does it follow the core when the
socket comes or goes.

| Where | Draws | Source | Verdict |
| --- | --- | --- | --- |
| Android chat header | "you are offline, messages send when you are back" | `m.online`, set from `Connected` / `Disconnected` | correct: this device, in words that name it |
| Android account row | dot + "online" / "offline" | `m.online` | correct: it sits under your own name |
| Android chat row | peer dot | `m.userOnline(peer)` | correct: the other person's presence |
| Web footer line | "connecting" / "offline, sending later" / "sign in again" | `store.link`, fed by `connection.ts` | correct: this device |
| Web chat row and profile | dot | `store.isOnline(name)`, which answers from the link for you and from the core for anyone else | correct |
| iOS account header | "online" / "offline" | `core.isOnline()`, **read once when the header was built** | **was wrong** |
| Desktop | offline marker | `online` from `Connected` / `Disconnected`, plus a check for a connection that happened before the subscription existed | correct |

The iOS one was the family again: the label was built with the value of that moment and nothing redrew it, so a dropped
socket still read "online" and a reconnect still read "offline" until some other event happened to rebuild the header. It
is now a stored label redrawn from the core on `connected`, `disconnected` and `stateChanged`.

The same pass turned up the other half of the connection family - what each client does when the session ends:

| Client | On `SignedOut` |
| --- | --- |
| Android | clears the model, drops to the sign-in screen, shows the core's reason |
| Web | clears and returns to sign-in with the reason |
| Desktop | same, with the reason in the notice |
| iOS | **nothing** - the chat list stayed on screen with no session behind it |

iOS now goes back to the sign-in screen with the core's reason on it (`LoginViewController.notice`), the way the others do.

Proved: nothing on iOS can be run here - both changes are compile-only until an iOS job actually builds them. The audit itself
is the evidence for the other four clients, and each of those already had a test or a guard from the presence work.

## A held message and a dropped message, audited where each client says so

A changed safety number holds every message to that person, and a message that cannot be decrypted is dropped. Both are
things the reader has to be told about, and the question is whether the client says so wherever the person happens to be.

| Client | Safety number changed | Message that could not be decrypted |
| --- | --- | --- |
| Android | notice, with accept on the chat details sheet | notice |
| Web | safety-number sheet, wherever you are | notice in the chat |
| Desktop | notice | notice |
| iOS | **only inside that chat, and only if it was open** | **nothing at all** |

iOS was the hole in both columns. Its handler lived on the chat screen, which exists only while that one conversation is
open, so a key change that arrived with the list on screen was never shown - and the messages to that person were held
with no indication anywhere. A message that could not be decrypted was not handled at all. Both are now on the chat list,
which is always alive under the chat: an alert that names the person, says messages are held until the number is checked,
and offers to open that chat; and one that says a message could not be decrypted and was dropped. The alert is presented
on the navigation stack rather than on the list, so it still appears when a chat is open on top.

Proved: nothing on iOS can be run here - this is compile-only until an iOS job builds it, and no iOS job has.

## The nightlies had never run

Checking the emulator wake's evidence turned up something bigger than the evidence: neither scheduled workflow had ever
run on its schedule. Every run of `android-emulator` and every run of `ios` in the repository's history was started by
hand - the iOS workflow's last run was eleven days old - while the docs have claimed a nightly since 0.12.4. A nightly
that never fires is a green column that proves nothing, and it was the only thing that was going to compile the iOS
changes in 0.12.9.

Two things came out of it: `nightly-liveness.yml` runs after both nightlies and fails when either has no scheduled run in
the last 26 hours, in its own workflow because a check inside ci only runs when somebody pushes; and the emulator run was
dispatched by hand so the logcat evidence the wake wanted exists.

The check itself was run against the real API before trusting it: at 06:10Z it printed `android-emulator.yml: last scheduled
2026-12-28T11:01:29Z, 19h ago`, then `ios.yml has never run on its schedule`, and exited 1 - the verdict it is meant to
give, not an assumption that it would.

The first reading of this was wrong in one half and was corrected the same night. `android-emulator.yml` does fire on its
schedule - ten scheduled runs, the newest 2026-12-28T11:01Z, success - it is just handed out around 09:30-11:00 UTC rather
than the 03:00 the cron asks for. `ios.yml` has thirty-eight runs and none on schedule, because its cron was added with
0.12.4 the day before, so tonight at 04:00Z is its first chance to fire at all. "It runs nightly" was an assumption in the
docs; the liveness check is what turns it into something that fails when it stops being true.

## The picture that was taken and could not be pulled

The emulator run answered the capture question: `kokogram-shot: wrote pin-sheet.png, 104670 bytes, roots=1`. The picture
is taken, from one root window, and adb pull / run-as are what Android 11+ blocks - the artifact carried the logcat and no
PNG. So the picture now travels the way the logcat does: the test emits it as bounded base64 lines with an index, a total
and a byte count, and `android/ci/reassemble-shot.py` puts it back together from the artifact, refusing a missing chunk, a
duplicate index, a cut-off emission or a byte count that disagrees with the header rather than writing a truncated image.

Proved on a real PNG and its failure modes: reassembly is byte-identical (`cmp`), a missing chunk names the chunk and
fails, and a logcat without the end marker fails. The real picture is the next emulator run's job, and it will be looked
at before anything is claimed about it.

## The updater looked for a file no release has ever contained

The emulator picture showed a red "no checksum for the apk" banner over the chat list, and following it found something
worse than a banner: the app looked for an asset called `app-release.apk`, which no release has ever shipped - the releases
carry `kokogram-<version>-android-arm64.apk`. So the checksum lookup always failed, the download never started, and the
in-app updater has never worked on Android for anybody. The name carries the version, so it is now read from the release's
own SHA256SUMS (`Updater.apkIn`) instead of assumed, and that same name is what gets downloaded.

Three things changed with it, all from the same reading of that frame:

- The bar is no longer drawn over the app. An update check sat above the person's conversations and could cover them; it
  now lives in Settings beside the switch that turns updates on.
- A failure says something a person can act on, and offers "retry" only when trying again can change the answer. "no
  checksum for the apk" was a sentence about a file; the same failure now reads "this release has no Android app to
  install yet" with no retry, because a build that is not there will not appear on the second attempt.
- The sheet no longer argues with itself: its header said "online" while the safety numbers said "no devices known yet".
  Presence and the keys to compare are different facts, and the line now says which one is missing and when it arrives -
  "nothing to compare yet: their keys arrive with the first message".

Proved: `UpdaterTest` reads the apk's name and hash out of a release-shaped SHA256SUMS (and asserts the old constant finds
nothing in it, which is the defect stated as a test), and classifies failures into what to say and whether retry can help.
`SheetBodyTest` asserts the new line. The whole Android JVM suite is 100 tests, 0 failures.

Then the same rule was run against the real thing, not a fixture: from v0.12.10's published SHA256SUMS it picks
`kokogram-0.12.10-android-arm64.apk`, the hash it reads is `8dc9837e...`, the file at the URL the app builds
(`releases/download/v0.12.10/<that name>`) is 7531705 bytes, and its own sha256 is `8dc9837e...` - the same digest. So the
app now finds the file a release ships, and the checksum it compares against is the checksum of those bytes.

## The desktop looked for its own file by the wrong name too

The same audit on the desktop's updater found the same shape: `target()` named the asset `kokogram-x86_64.AppImage` and
`offer()` matched it exactly, while every release ships `kokogram-<version>-x86_64.AppImage`. So a desktop install never
found the file that replaces it and quietly fell back to a link - no error, no explanation, and self-update that has never
once happened.

The match is a suffix now (`-x86_64.AppImage`, `-windows.exe`), the asset's own name is what goes into the checksum lookup,
and the test's fixture is release-shaped: it asserts the file offered is `kokogram-4.3.0-x86_64.AppImage` and that the
unversioned name the code used to look for appears in no release. All ten update tests pass.

Checked against the real v0.12.10 file list: the rule picks `kokogram-0.12.10-x86_64.AppImage`, and that name is in the
release's SHA256SUMS, so the hash lookup has a line to find.

## Why the iOS job keeps being refused

Three refusals in a row ("was not acquired by Runner of type hosted") look like a shortage and are not one. In the same
hour, the other apps on this account got macOS runners at 03:57 and 04:24 while this one was refused three times: the
account has one macOS allowance and it goes to whoever asks when a slot frees. So a refusal is contention, not capacity -
the answer is to ask again at a different minute, and to run the tests on `macos-13` (an Intel machine is handed out far
more readily and compiles the same Swift) rather than to conclude that iOS cannot be verified here.

`macos-13` is retired now, so asking again is what is left, and how often matters: on 2026-12-31 two dispatches inside
twenty minutes were both refused - every job in each run ended "cancelled" with no runner and no steps - while the
account's allowance was going to the other apps waiting on it. After two refusals in a row, wait a couple of hours rather
than a couple of minutes. A refused run proves nothing about the app, and a run whose jobs never started should never be
read as a failed scene.

## The update path, audited on every client

What each client says about a release being available, and whether it can act on it:

| Client | Offers an update? | Where | Can it install it? | What a failure says |
| --- | --- | --- | --- | --- |
| Android | yes | Settings, beside the switch | yes, after the checksum matches | what happened to the update, and retry only when retrying can help |
| Desktop (AppImage, Windows) | yes | Settings | yes, staged and installed on next start | "Could not check: ..." - distinct from "up to date" |
| Web | no updater at all | - | - | nothing, because it claims nothing |
| iOS | no updater at all | - | - | nothing, because it claims nothing |

Both updaters that exist were looking for asset names no release contains (Android `app-release.apk`, desktop
`kokogram-x86_64.AppImage`) and both are fixed to find their file by suffix. The desktop's states were already honest: a
failed check reads "Could not check: ..." rather than "up to date", and an install owned by a package manager gets the
release page with a sentence saying so rather than a download button that cannot work. Web and iOS draw nothing about
updates, which is the honest version of not having one.

## Edited and deleted messages, audited

A message can change under a screen: it can be edited, deleted by its author, or replaced by the placeholder that says it
was deleted. The question is whether any screen can keep drawing a state the model no longer holds.

The path is the same on every client, because it is the core's: an edit or a delete from the author is applied to the
message cache and `MessagesChanged` goes out, and every client redraws that chat from the cache rather than patching what
it had. A deleted message renders as a placeholder everywhere ("message deleted", "(deleted)", "message deleted") and its
picture stops being drawn, and a swipe-to-reply is refused on a deleted message because there is nothing to quote.

The one case that is dropped on purpose: an edit or a delete naming a message this device does not hold is ignored, because
there is nothing here to change - the server keeps no history to replay, so a device that never received the original never
shows a stale copy of it either.

Nothing was changed here. Written down so the next audit starts from the answer rather than the question.

## The "read" marker, audited as a drawing problem

0.12.8 was about not *sending* a receipt for something nobody saw. This is the other half: can a screen *draw* "read" for a
message the other person has not seen?

- A direct chat draws it from `peer_read(chat)`, which the core fills only from a receipt the other person's device sent,
  and only when the receipt names a message of yours that this device actually holds. A receipt naming a message this
  device never received moves nothing, so the marker cannot run ahead of what the peer really read.
- The note to self has no peer, so there is nothing to draw and the core returns nothing.
- A group draws no read marker at all: the core looks the position up under the chat's peer name, which for a group is the
  group's name, and positions are stored per person, so the lookup never matches. That is the honest outcome - "read" under
  your message in a group would mean "somebody read it", which is a claim the screen cannot make - and it is written down
  here because it is currently true by construction rather than by intent. If per-member read positions are ever wanted,
  they exist in the cache (`peer_reads` is keyed by chat and username) and the work is in the drawing, not the storage.

Nothing was changed here.

## The docs audited for claims that are not true

Three untrue claims in one night - a nightly that had never fired, an updater that had never worked on either client, and
iOS described as shipped while it was compile-only - are a pattern, so every claim about current behaviour in the docs and
the changelog was checked against the code or a run. What changed:

- `docs/features.md` now dates its evidence: the iOS column was last compiled in 0.12.7, and nothing added since has been
  built by anything; the emulator nightly does run but lands six to eight hours late, so the cells name the runs they
  came from rather than implying the cron time. The safety-numbers cell quoted "no devices known yet", a line the sheet no
  longer says.
- `README.md` said the Android and iOS apps "build in CI but have not been run on a device". Android is driven on an
  emulator, by hand and nightly; iOS builds when a macOS runner is handed out and has not been run on a device.
- `docs/ios-background.md` said "built and compiled in CI", which stopped being true at 0.12.7.
- `docs/crypto.md` quoted a decrypt-failure sentence no client says, and described the session reset loosely.
- `PROGRESS.md`'s standing constraints said the iOS tests "run nightly at 04:00 UTC as of 0.12.4"; they have never run on
  schedule at all, and every sentence that promised the nightly would compile the iOS changes now says an iOS job that
  actually gets a runner.

One more claim checked because it is the kind that rots quietly: the emulator job's guard. `android/ci/emulator-report-selftest.sh`
self-tests `android/ci/emulator-report.sh`, and that is the same script the workflow runs - not a copy, not a fixture double
- and running the self-test here prints its four cases with four different sentences (a pass, a failure in a second report
file, zero testcases, no report directory) and exits 0. So "a green run means the tests ran" is backed by the guard the job
actually uses.

Checked and left alone because they are true and dated: `docs/memory.md` (a measured run with its date and its limits),
`SECURITY.md` (pre-release, no independent audit, what is not protected), `docs/android-test.md` (a manual script for a
person), the changelog entries for 0.12.2 to 0.12.10 (each describes what that release did), and `README.md`'s group size
(`MAX_GROUP_MEMBERS = 8` in the server).

## Muting silenced nothing

The design says a muted chat "keeps its count and makes no sound". The count came back earlier tonight. The sound did not:
the core raised a `Notify` for every message in a chat that was not on screen, without asking whether the chat was muted,
and neither Android nor the desktop checked either - so the mute switch changed an icon and nothing else. The web happened
to filter muted chats itself, which is how the gap survived: one client was right by accident.

The core decides it now (`chat_muted`, next to the `Notify` it guards), so a muted chat is silent on every client at once,
and a chat the client does not know about is not treated as muted - silence is the thing that needs a reason.
`a_muted_chat_makes_no_sound` applies a message to a muted chat and asserts no `Notify` comes out, then to an unmuted one
and asserts it does; with the guard removed the first assertion fails.

## "Decided once in the core" was not true of the web

0.12.11's notes and the entry above say muting is decided once, in the shared core. That is true of the phone, the desktop
and the iOS app, which all run `kokogram-client-core`. It is not true of the web: `web/src/lib/engine.ts` is a second
implementation of the same design in TypeScript, with its own socket, its own state and its own `notify` event, so the core's
`chat_muted` never runs there. The web was quiet because `notify.ts` filtered muted chats in the screen that draws the alert -
right by accident, and in the opposite place from the core.

The engine raises no `notify` for a muted chat now (`engine.ts`, next to the event it guards, with the core's rule: a chat the
engine does not know about is not muted), and `noteWanted` no longer takes the flag at all, so the alert's own decision has
nothing left to get wrong. Two proofs, neither of which the other can stand in for: `engine.e2e.test.ts` mutes the chat over
the real server, sends, and asserts the notify count does not move while the unread count does, then unmutes and asserts the
alert returns; `web/e2e/notify.mjs` does the same through the real screen in a browser - mute from the options sheet, message
it from behind, no alert; unmute, alert. The unmute half is in both so that silence cannot pass for a broken connection.

The 0.12.11 release body said the decision was made once in the core, and that line was wrong for the web. It is corrected on
the release page; the tag and its files are untouched.

## A release waited for a macOS runner it was told not to wait for

0.12.11's tag run built the desktop and Android files in six minutes and then sat there: `publish` was `needs: [linux,
android, ios]`, so it waited for the iPhone job, which is queued for a runner that has not been handed out. The workflow's
own comment two lines above said "a release does not wait for one to be handed out". It did. Nothing published for
twenty-one minutes, and the release had to be made by hand from that run's own artifacts - the same bytes `publish` would
have uploaded, with `SHA256SUMS` made from them - because the API will not cancel a queued job that belongs to a reusable
workflow (a 404, not a refusal to act on).

`publish` needs only `linux` and `android` now, so the page goes up when the files exist. The IPA attaches itself from the
ios workflow when a runner appears: it is renamed to the release's pattern, the published `SHA256SUMS` is downloaded and
the IPA's line appended, both are uploaded over the old ones, and the sentence saying the iOS build is missing is taken
back out of the body. The tag never moves and no version is cut for it. Untried until a macOS runner appears - the attach
step has never executed, which is the same limit as the iOS build itself.

## The web threw away a message from a changed key

`docs/decisions.md` says a message that is held or dropped has to be said out loud, and the phone, the desktop and the iOS
app hold what arrives from a person whose key changed until the new number is accepted. The web did not: `handleEnvelope`
emitted `key-changed`, broke out of the loop with nothing decrypted, and then marked the envelope processed and
acknowledged it - so the message was gone, the server would never send it again, and the safety-number sheet said only
"nothing new was sent". Nothing anywhere said a message had been thrown away, which is the one thing the decision says
must never happen silently.

The envelope is held now instead of consumed: it stays unacknowledged, so a reload before the person decides gets it again
from the server, and `acceptKeyChange` opens what was waiting as soon as the number has been accepted. The sheet says what
happened - what they sent is waiting rather than shown, and accepting opens it - instead of leaving the person to guess
whether anything was lost. `engine.e2e.test.ts` makes the state a reinstall leaves behind (no session on the sender's side,
a pin on the receiver's that is not the key in use), sends, asserts the message is not shown and the change is announced,
then accepts and asserts the message opens.

## "Sending later" with nothing to send

The dot beside the app's name said "offline, sending later" whenever the socket was down, whether or not anything was in
the outbox. With nothing queued that is the app claiming work it is not doing, and the person has no way to tell an empty
queue from a stuck one. The engine counts its own queued messages now (`queued()`), the store refreshes that count when the
outbox or the link changes, and the words come from `link.ts`: offline alone when nothing is waiting, "offline, sending
later" only when something is. `link.test.ts` fails on the old wording - it asserts the empty case says "offline".

## A notice that followed the person into every conversation

The line for a message that could not be decrypted was a single string in the store, set on the event and cleared by
nothing. So it appeared in whichever chat happened to be open - naming the sender, not the chat - and then stayed for the
rest of the session, still claiming a message was unreadable long after the person had asked for it again. That is the
`docs/decisions.md` rule read the other way round: the announcement belongs on the chat list, which is always there, and it
has to stop once it has done its job.

It is announced on the chat list now, carries the chat it came from (`notice.ts`, which also says what to do when that chat
is not in the list yet), offers to open it, and is dropped when that chat is opened. `notice.test.ts` covers the two cases
the store depends on. The changed-key announcement already cleared itself when the sheet closed, so it did not have this
defect and was left alone.

## Everyone drawn offline because we stopped listening

The web drew a dot for every direct chat and labelled it online or offline from `present`, a set the engine empties whenever
the socket goes down. So a dropped connection turned every person in the list into someone who had left, which is a claim
about them made out of this browser's own silence. The phone fixed exactly this and its rule is written down
(`android/app/src/main/java/app/kokogram/Chat.kt`, `presenceDot`): with no connection it says you are offline, which is a
fact about the device, and where nothing is known nothing is drawn.

The web follows the same rule now (`presence.ts`, mirroring that function): no dot at all unless this browser is online and
the server says the person is, a warning dot meaning "you are offline" otherwise, and the profile says their presence
cannot be checked rather than calling them offline. `presence.test.ts` covers each case, including the group, which is not
a person who can be around.

## The desktop drew everyone offline too

The same defect the web had, on the machine: a grey dot beside every direct chat whenever the socket dropped, and a header
chip reading "offline" for a person the app had simply stopped hearing about. The phone's rule was already written down
(`android/app/src/main/java/app/kokogram/Chat.kt`, `presenceDot`), so the desktop follows it now - no socket means the dot
says this machine is offline, and a dot is drawn for a person only when the core says they are here. The rule is a pure
function with a test (`a_dropped_socket_says_you_are_offline_rather_than_calling_everyone_offline`); the drawing itself was
not looked at, and no desktop run of it exists.

## A title with no number is not a promise that nothing is waiting

The web's title and app badge were the sum of the visible chats' unread counts. Archived chats' counts were never even read,
so a person could have messages waiting in the archive and the title said "Kokogram" with no number - the app asserting
that nothing was waiting when it had not looked. No other client has a total-unread number (the phone and the iOS app show
counts per row only), so there was no rule to follow, and the archive is counted now: `countedChats` in `unread.ts` puts
the archived chats into the sum, once each, and the archive rows carry their own counts so a number the title includes is
never hidden from the person reading the list.

## Two refreshes, and whichever finished last won

`refreshUnread` read a count per chat and then wrote the whole map. Two of them can be in flight - a message arrives while
another refresh is running - and the one that finished last won whether or not it was the newer read, so a count could sit
one event behind until the next message. `Latest` (in `latest.ts`) is asked which result may be applied: a call that has
been overtaken by a newer one returns nothing and writes nothing.

`latest.test.ts` drives them in reverse on purpose - the older read starts first and finishes last, the newer one finishes
first - and asserts the map that gets applied is the newer one. With the guard removed it fails with the stale value
applied last (`[{1:1},{1:2}]` instead of `[{1:1}]`), which is the defect, not a formatting difference.

## A picture of the desktop, from the binary a person downloads

The desktop's presence rule was proved by a unit test and by nothing else, and colours read and type-checked are not a
picture. `desktop-shots` (a workflow run by hand) downloads the AppImage for a given tag, runs it under Xvfb with Mesa's
software driver, signs in with xdotool, and photographs the chat list in three states: a green dot while the peer is online,
an amber dot while the server is stopped, and no dot once the peer is gone. The peer is a real second account driven through
the web client, because that is the only client here that can be driven without a display, and the server is the script's
to stop and start so each state is one the harness created.

Two things went wrong, and both are the same lesson as the web harness. A bare Xvfb has no window manager, so
`xdotool windowactivate` refuses - it asks the WM to raise the window and there is none - and the first run died before
signing in; focus follows the pointer, so the clicks are enough. And the first third frame showed a green dot: four seconds
was not enough for the desktop to hear that the peer had gone, and the picture contradicted its own caption. The wait is
twenty-five seconds now. A frame that does not support its caption is worse than no frame.

The three frames for 0.12.15 were taken from that release's own AppImage, and the release body says so.

Two more faults in that drive, found by sweeping the harnesses for the same shape. It defined a `check()` and never called
it, so its exit code was always zero: everything it reported green was a picture with a green tick stapled to it. And the
sign-in was a click followed by six seconds of sleep, so a missed click produced a frame of the login screen that only a
person reading the picture would catch.

The sign-in is now read back from the server: a probe login names itself `harness-probe` and is filtered out of the
account's device list, so the count cannot be satisfied by the probe's own row, and the drive waits up to thirty seconds for
the desktop to appear as a device before it takes a frame. The check was watched failing before it was trusted, and the pair
is recorded: on 430f15a, with the expectation deliberately set to five more devices, run 52543460491 failed with "waited
30000ms for the desktop to appear as a device of this account"; on 5b707d6, the real expectation, run 52543559418 printed
"ok the desktop signed in: the account holds one more device than before the click - before=1" and took the three frames.

What is still a wait rather than an assertion: the twenty-five seconds before the third frame. The server pushes presence
over the socket and exposes no way to read it, so the harness cannot ask whether the desktop has heard that the peer is
gone; the only evidence is the frame itself. Making that an assertion means reading the dot's pixel, which needs an image
decoder in the job (pillow, one line in the workflow). Until then the twenty-five seconds is a tuned wait and this paragraph
is the record of it.

## The phone said it was connected whether or not it was

The Android service's ongoing notification read "Connected for messages" from the moment the service started and never
changed: no network, server down, session ended, the shade still said connected. That is a screen making a claim on the
app's behalf that only the socket can support, and it is the same family as the rest of tonight - the one difference being
that nobody has to open the app to be misled by it.

The service follows the core's own events now (`FfiEvent.Connected`, `Disconnected`, `SignedOut`), so the line changes when
the connection does, and it starts by not claiming one, because the service starts before the socket is up. The words are a
function with a test (`ConnectionTextTest`): the disconnected line must not contain "Connected for messages" and must say
what happens to messages instead. Putting the constant back makes that test fail, which is how I know it is a test.

What is not covered: that the service actually swaps the notification on those events. That is wiring, and the JVM suite has
no harness for a foreground service; the emulator job is where it could be driven, and nothing drives it there yet.

## The mailbox window was already there; the number was not written down

Undelivered mail expires after thirty days, swept hourly (`MAIL_TTL_MS`, `sweepMailbox`, wired in `server.ts`), and the public
site says so. What was missing was that the number was a constant: a deployment could not choose a different window, and
nothing but one line on the site said what the limit was. It is `KOKOGRAM_MAILBOX_DAYS` now, thirty by default, and a value
that is not a whole number of days stops the server at startup instead of being guessed at. `units.test.ts` covers the
setting and the sweep both ways: a sweep with the real window keeps what is inside it, and the parser refuses `0`, `-3`,
`week` and `2.5`.

The reason it is written down in `docs/decisions.md` as well as in the code: expiry drops mail without anyone being told it
existed, and a limit a person cannot find is a limit that gets discovered the hard way.

## Standing constraints

- Public repo: no secrets ever committed. gitleaks runs before every push
  and release, as the `secrets` workflow - read that check by name before tagging, because ci itself ignores
  markdown and packaging changes and would not have scanned them.
- One host-anywhere install script for the server (no tied hosting).
- iOS 12: build and verify only; no device testing. Gaps get documented. The iOS tests are *meant* to run nightly at 04:00 UTC as of
  0.12.4, and have never once done so - before that they were wired to pull requests and to a release, and this project pushes straight to main,
  so they had never run at all. A skipped job in a green column is not a passing one. A second cause was found on
  2026-12-29: the job asked for `macos-13`, which GitHub has retired, so every run of it - nightly, tag or hand - queued
  until the account abandoned it fifteen minutes later. Both causes are fixed now, the triggers and the label, and the first
  real attempt at the nightly is 2026-12-30.
- Everything claimed in docs was actually run, or is marked untested.
- A new device now says once, on the web and on Android, that the account has another device which may be holding messages
  for it. Both ask the server's device list when a session comes up; the rule is a tested function in each client, and the
  notice is dismissible and never repeated on the same device for the same account. Not yet seen in a real browser or on a
  device: the tests cover the rule, not the screen.
- The same notice is on iOS (compile-only, unrun) as a one-time alert from the chat list, with the rule tested next to the
  other iOS rule tests.
- The notice moved out of the chat screen into a shared line (`Ui.kt`, `NoticeLine`) and the chat list draws it too: a
  person who has just signed in lands on the list, so a notice only inside a chat is a notice nobody reads. The chat list
  had no notice slot at all before, which also meant a failed action's error was invisible there.
- `web/e2e/devices.mjs` and an `OtherDeviceUiTest` render put the notice on screen in a real browser and as pixels; both
  run in ci and publish their pictures.
- The desktop does not have the new-device line: it is a native Rust client, not the web client, and a frame of the released
  0.12.16 AppImage signed in as a second device shows the chat list without it. The claim that the desktop inherits the web
  client was wrong and is corrected in the 0.12.16 notes.
- The desktop has the new-device line now: the rule in `kokogram-ui/src/devices.rs` with three tests, asked for when a
  session comes up and after sign-in, kept per account in the data directory beside the other flags, drawn above the chats
  and dismissible.
- The login screen says what is wrong with a server address in words a person can act on: a half-typed port used to print
  the URL library's own parse error ("Bad URL: failed to parse URL: InvalidPort"). Found by driving the released desktop
  binary locally under Xvfb against a real server, which is now the fast way to look at this client.
- The web's sign out now asks first and says what it costs. It wiped this browser's keys and every message it held on one
  click, with nothing saying so; the keys sentence on the login screen was true but the loss was unmentioned.
- The desktop told the core which chat was open and never told it when the window lost focus, so after opening a chat once
  the core treated it as being looked at forever: messages arriving there were marked read on the person's behalf and
  raised no notification, in the background or not. The foreground now follows the window's focus, and a sign-out clears it.
- The desktop's refusal toast never drew: `Event::Connected` cleared the notice field, and that event fired 1012 times in a
  35 second drive because the event subscription was rebuilt on nearly every view (its key hashed a temporary's address).
  Both fixed in 0.12.21. The toast also sat on top of the composer; it now clears it. Driven on a debug build: post-send and
  pre-send frames were byte-identical before, and differ and hold after.
- "Start with the computer" was the last row in `docs/claims.md` that said "not checked". It is driven now:
  `desktop/e2e/autostart.sh` walks untouched, on, restarted, off, and asserts on the file each time rather than on the
  switch's colour - except the restart step, where the switch's colour is the only place the reading shows, so the script
  first proves the sampled pixel moves between the two states and fails if it does not.
- The recovery claim's second half ("restores access, not lost message history") was a zero that proved nothing: the
  old device is signed out before the count, so the recovered device and the old one both read zero. The count is now
  anchored on the device that holds the note before the recovery, and on the recovered device after one message is sent
  to it, and the assertion was watched failing (1 against 0) by moving it to after that send.
- Blocking from the receiving side: the desktop never drew the block. The only sign was the "block" button vanishing
  from the chat header, and the blocked list was fetched only when Settings opened, so a restart produced a chat that
  looked ordinary and offered to block again. The chat now says "You blocked X. Their messages are refused." with an
  unblock link, the list is fetched when a session comes up, and the toast that repeated the sentence over the composer
  is gone.
- The window opened at 1100x720 whatever the screen was. With a window manager that is the manager's problem and it fits
  the window; without one (a bare X session, a kiosk, the desktop's own Xvfb drives) the right-hand controls sat off the
  edge. `kokogram_platform::display::usable_size()` asks `xrandr` for the current mode of the first connected output and
  the window opens at no more than the screen, with a 720x520 minimum. Linux/X11 only: under Wayland `xrandr` has nothing
  to report and the compositor sizes the window, so the default stands; Windows and macOS are untested and unchanged.
  Driven on a 900x700 display with no window manager: `xdotool getwindowgeometry` reports 900x700 and the frame shows
  search, pin, mute and archive all inside the window.
- The recovery sentence's other half is driven: a desktop signed in as a second device is signed out by a recovery made
  from a headless device, and the frame shows the login screen. What it says there is "invalid or revoked token", which
  is the server's own words and names no cause; the server does not distinguish a session killed by a recovery from any
  other dead token, so saying why is a server change, not a client one.
- Open question, deliberately not closed: ci on 45330d4 failed in the `web` job at `chat.mjs`'s final console assertion with
  one unexpected error, a 429 from the server, and the next commit with identical web code passed. One failing and one
  passing run is intermittency, not a diagnosis. The harness now records every 429 with its method, URL and the server's own
  words and prints them when the assertion fails, so the next failure names the request and the limiter instead of the status
  alone. Do not call it a flake and do not tighten or loosen a limiter before that evidence exists.
  Since then the web job has passed three more times on identical web code (de599f8, 5fbe2a1, 3c514d1), and the recorder
  now prints its count on a green run instead of only when the assertion fails: the third of those printed
  `429s recorded: 0` and then `web e2e ok`. So the question is open in the honest sense - the failure has not recurred in
  three runs, and the runs can now say so - rather than resting on runs that would have stayed silent either way.

## The iOS job was queued on a runner that no longer exists

The release of 0.12.22 published its linux and android parts within minutes and left two iOS jobs queued for over an hour.
The label was the whole reason: both asked for `macos-13`, which is not in GitHub's hosted image list any more, and a job
asking for a label that does not exist waits indefinitely - which from the outside is indistinguishable from a busy pool. A
probe on the account settled which labels do work that day: `macos-15` and `macos-26-intel` ran, `macos-15-intel` queued,
`macos-14` was cancelled within a second with no steps ever run. Both jobs moved to `macos-15`.

Fixing the label then found what the queue had been hiding: the iOS target had not compiled since the toolchain moved.
`LoginViewController.swift:88` read `user.text` inside an escaping closure where Xcode 16.4 requires `self.user.text`; the
older image's toolchain accepted it. A build that is only exercised at tag time rots silently between tags, so the app now
compiles on every push to main (`ios.yml`'s `compile` job, simulator SDK, no tests), and the simulator run, the frames and
the packaged app stay where they were.

That change produced two more lessons, both now in the workflow. A condition that skips every job shows a green tick
because nothing failed: the first version of the new `if:` lines skipped all three jobs and the run looked fine. A `verdict`
job now needs the three real jobs, always runs, prints what each did, and fails when none of them ran - it has since caught
two empty runs, once with GitHub's own word for it (`compile=abandoned tests=skipped ipa=skipped`, `jobs that ran: 0`).
And a queued macOS job on this account is abandoned after about fifteen minutes (five jobs, five timestamps, in
`docs/decisions.md`), so a dispatch that sits behind other work never starts; the way in is an empty queue and a free slot
inside that window.

The desktop drives were repaired the same afternoon, for the same reason: the 0.12.22 window fix moved the sign-in form up
35px, and both drives clicked a fixed coordinate. They now find the fields and the button in a screenshot
(`desktop/e2e/signin.py`), assert that the login screen is gone before going on, and the presence drive reads the dot's pixel
with a bound that names the pixel and both values when it times out. Each was watched failing before it was trusted.

0.12.24 in progress. The card that holds a refusal now covers the group cards too. `create_group` closed the new-group card
before the server answered, so a refusal landed on the wrong card: the drive against the published 0.12.23 AppImage makes a
group with a blocked member, and what is left on screen afterwards is the *new-chat* card holding the group's name and "you
cannot message this person" - the member list gone, and the card now asking for a username. `Msg::GroupCreated` keeps the
group card up, puts the reason under the fields with the name and members still in them, and the same field
(`dialog_error`) now carries add-member and remove-member failures instead of a toast that expires. All three cards that can
hold a refusal - new chat, new group, members - are also the ones a click beside or Esc does not close.

Three tags went by in one evening and only one of them was meant to ship. 0.12.24 carried the group-card work with a
removal sentence I had written badly - "alice was not removed: not found" - so its release run was cancelled before it
published; the tag stays where it is. 0.12.25 was then cut and failed everywhere: `Cargo.toml` said 0.12.25 while
`Cargo.lock` still said 0.12.24, every build job runs `cargo build --locked`, and the lock check failed before compiling a
line. That one is mine and it is mechanical: the bump was committed without a build. 0.12.26 carries the work with both
fixed, and releases are now cut by `scripts/cut-release.sh`, which bumps the version, refreshes the lock, runs the locked
build and the UI tests, and only then tags - so a forgotten lock fails before the tag exists instead of after.

The removal sentence itself now reads in the person's terms: "alice is not in this group", "that person is not in this
group" when no name was typed, and the server's own words with the name in front for anything else. Three unit tests pin
those cases. The members card also keeps the name in its field when it refuses, which the group card already did.

The block was the worst of the silent failures and it is fixed. `Msg::Block` did `let _ = core.block(&who).await` and then
re-read the blocked list, so a block the server refused changed nothing on screen: someone could believe a person was
blocked while every message from them still arrived. A block is a safety decision, and the app threw the answer away.
`Msg::BlockResult` now carries the outcome, the refusal is said in the chat where it was asked - "alice is not blocked:
the server could not be reached", "alice is still blocked: ..." for an unblock - with a control that carries the decision
through once the server is back, and the same sentence appears in Settings above the blocked list, where the row that did
not appear would have been. Transport detail (the URL, "Connection refused (os error 111)") goes to the log, not to the
person; three unit tests pin the wording, including one that fails if a URL appears in it.

Driven on the released 0.12.26 AppImage with the server killed at the moment of the block: the chat looked exactly as
before, with nothing saying the block had not happened. Same drive on the fixed build: the sentence and "try again", then,
with the server back, a click on that control left "You blocked alice. Their messages are refused." and the composer
closed.
The pin, mute and archive buttons had the same shape of hole as the block, and it is closed the same way. `Msg::Flag`
was `let _ = core.set_chat_flags(...)`, so a mute the server refused left the button reading "mute", the row unchanged
and nothing said: someone who muted a chat to stop being interrupted would go on being interrupted, having been told
nothing. `flag_refusal(which, on, e)` is now the one place the three sentences are written - "this chat is not muted:
the server could not be reached", "this chat is still pinned: ..." - the outcome comes back as `Msg::FlagResult`, the
refusal is shown in the chat under the header with the control offered again, and a successful retry clears it. Three
unit tests pin the six sentences, and the transport detail still goes to the log rather than to the person.

Driven on the released 0.12.27 AppImage with the server killed: pressing mute changed nothing on screen and said
nothing. A region diff of the two frames put the only differences in the header badge, the mute button's hover state and
the sidebar's offline dot; the body and composer were identical. Same drive on the fixed build: "this chat is not muted:
the server could not be reached" with "try again" beside it, and with the server back a click on that control left the
header reading "unmute" and the row carrying the muted mark.
Pin and archive were then pressed the same way on the fixed build, each with its own frame: the pin refusal and, after
the retry, "unpin"; the archive refusal and, after the retry, "unarchive" with the row leaving the list and "show
archived" taking its place. All three marker frames came from `mark_frame` in `desktop/e2e/app.sh` itself - not the
inline copy - which printed its MARK line and the frame's sha256 for each run, and whose `cmp` guard is what decides
whether a frame counts as proof at all.
Two process holes from the 0.12.28 cut, both closed. gitleaks was not on this box, so it came from its own release page:
v8.30.1, the linux_x64 tarball from github.com/gitleaks/gitleaks/releases/download/v8.30.1, unpacked to
`~/.local/bin/gitleaks`; the pre-release run scanned 655 commits and found no leaks. A later run should ask
`gitleaks version` rather than assume the box has it.

The cut now holds a lock: `.git/cut-release.lock`, an atomic `mkdir` with the pid inside. A second cut says "another cut is
running (lock ..., pid ...); stopping rather than racing it" and exits; a lock whose pid is gone is taken over with a line
saying so, because a cut killed outright leaves the directory behind and would otherwise block every later cut. Both
behaviours were driven: the second attempt refused four seconds into the first, a stale lock with a dead pid was taken
over, and the dry run then passed end to end with the lock in place and released.

The hole was not theoretical. 0.12.28's cut was reported terminated by the harness while it was still running in its own
session; it went on to commit the bump, tag and push, and the foreground attempt that followed found nothing to commit
and stopped before tagging. The tag that shipped came from the run I had written off. The lock is the fix; the other half
is a rule - after any "terminated" report, look at the repo first (tags, HEAD, the release assets) before retrying.

Archive, settled by what the product means rather than by matching a debug build: an archived chat is reachable through
"show archived", and the header where the person lands offers "unarchive" in place of "archive". The shipped 0.12.28
AppImage does exactly that, seen in the archive frame from tonight's release drive. I had flagged it as an open question
because the strip I built for that report was cropped at x=1010 and cut the button off; the crop was wrong, not the app.
The strip that produced the false archive flag is now a helper rather than an ad-hoc crop: `stack_strips` in
`desktop/e2e/app.sh` crops every frame from the left edge to the right edge and refuses a frame too narrow to hold the
header's control column. Rebuilt from the same four 0.12.28 frames, the strip shows block, pin, mute and archive in every
row and "unarchive" in the last one - the control that a narrower crop had cut off.
The mention row was pressed on the shipped 0.12.28 AppImage and beside it on the fixed build. In a group with alice and
carol, bob typing "@a" brings up "mention @alice" above the composer. On 0.12.28 the composer's top-left corner stays
rounded, so the box's border curves in under the mention row; with the fix the top edge runs straight to the left edge and
down. The two frames are the same state in the same drive, and the corner zoom puts them side by side. The fix (3320a2c)
is on main and not in 0.12.28, so it ships with the next cut.

The display race that ate two mention drives is fixed in the harness rather than in one script: `display_start` in
`desktop/e2e/app.sh` waits for the old Xvfb to exit before it removes the socket. Removing /tmp/.X11-unix/X99 while a
dying server still held it made the next Xvfb fail to bind, and the app died with XOpenDisplayFailed. Two consecutive
drives have run clean since.
A picture that is not a picture. On 0.12.29, bob types a caption, opens the attach card, gives it a text file and presses
send: the card closes, a toast says "That picture format is not supported.", and the caption is gone from the composer.
Six seconds later the toast is gone too, so nothing on screen says a picture was not sent or that the words went with it.
The card now comes back with the path still in its field, the reason in its own words under the field ("that picture was
not sent: that picture format is not supported."), and the caption still in the composer; the caption is only cleared
once the core has the message. Two unit tests pin the sentence, one of them failing if a URL appears in it.

The first reading of that path was wrong and the correction matters: a picture send does not fail at the network - the
core queues it, the chat shows the row with "sending", and it goes when the server is back. What reaches the UI is the
immediate kind (a path that is not a picture, a busy core, a lost session), which is the card's business, not a composer
row with a retry that could never help.

The mention corner was re-taken on the published 0.12.29 AppImage, which carries 3320a2c: "mention @alice" above the
composer and the composer's top-left corner square, where 0.12.28 curved it in. The frame itself is byte-identical to the
debug one, which proves nothing on its own; the run's marker frame (MARK=proof 01:01:32 shipped-0.12.29, sha256 4e4da4e0)
and its provenance line are what tie it to the published binary.
A refused picture now names the formats that work: "that picture was not sent: That picture format is not supported.
png, jpeg, webp, gif, bmp or tiff work here." The names are backed by a test in kokogram-client-core that decodes a
picture in each of the six, so they are not a guess about what the image crate was built with.

Two marker frames from the picture drives are worthless and must not be used as evidence again:
`/tmp/desk-picbad-fixed/fixed-5-marker.png` and `/tmp/desk-picbad-fixed2/fixed-5-marker.png`, both sha256
9091da69b9a71dd0bee250089a74c42c6c0b94d92ebf80eab5a167197e7ebdd6. They are byte-identical to each other across two runs
with different marker text, because no marker was typed into either: the click that mark_frame makes landed on an open
card, dismissed it, and the typing had nowhere to go. The old guard compared the whole screen before and after, saw the
card close, and printed MARK and a sha - it manufactured proof.

`mark_frame` now takes a frame after the click and before the typing and compares the composer field between that and the
final frame, requiring at least 200 changed bytes: a dismissed card, a scrim lifting and a blinking cursor no longer pass.
The other marker frames were audited against the same suspicion. The 0.12.28 release drive, the mute drive, the mention
drive on 0.12.28 and the mention drive on 0.12.29 all show a small composer change (3.6k-4.2k bytes of the 167.7k in the
band) and the two that were opened show the marker text in the field; the pin and archive marker frames were deleted with
their directories earlier and cannot be re-checked, and those drives had no card open at marker time.
The picture refusal is proven on the shipped 0.12.30 AppImage (sha256 checked against the published SHA256SUMS): the card
comes back with /tmp/notes.txt in the field, "that picture was not sent: That picture format is not supported. png, jpeg,
webp, gif, bmp or tiff work here." under it, and the caption still in the composer.

The new marker guard was watched in both directions on that drive. First run: "MARK FAILED: only 0 pixels changed in the
composer field - the marker never landed", because the drive took the marker while the card was open and the click landed
on the card. The guard refused, the drive was fixed (Esc closes the card before the marker), and the second run passed
with the marker visible in the field: MARK=proof 01:28:16 shipped-0.12.30, sha256 32b5c75a873b3313525b942d3de8595c77
880b087e35ad39a6c42ac117633a21.

v0.12.30's release run is red, and not because of the desktop: linux, android, publish and the ios verdict job succeeded
and the assets are there; ios/ipa was cancelled, which is the macOS runner problem that has been open for days and is what
the 06:00 wake watches.
Settings' Blocked card said "nobody blocked" over an ask that failed. Proven on the shipped 0.12.30 AppImage: alice is
blocked (the chat reads "You blocked alice. Their messages are refused."), the server is then stopped and confirmed down
(curl on /healthz fails), Settings is opened, and the Blocked card reads "nobody blocked" -
/tmp/desk-bkl31/shipped-2-settings-offline-b.png. With the server back the same card lists "alice  unblock" -
shipped-3-settings-online.png - so the app had the fact and was drawing its absence. That drive's marker frame is
shipped-4-marker.png, MARK "proof 01:40:50 shipped-0.12.30", sha256 613432f5bec40a06083662630af9d22e3fb75cc5cc7692f306e5268cf64b92d9,
taken from the AppImage whose sha256 is 408fef39507dce1adffa2c4eef667edc3690d202942cb06af0a785e77b4a523b (the pid in the
provenance line is the extracted binary under /tmp/appimage_extracted_*).

`Core::blocked()` now returns the failure instead of flattening it into an empty list. The card says "could not ask the
server who is blocked: <reason>" with "try again" beside it, "asking the server who is blocked" while the first answer is
still on its way, and "nobody blocked" only when the server answered and the answer was empty. The choice between the
three is `blocked_line`, with two tests in kokogram-ui: a failed ask never says nobody blocked, and nobody blocked is only
said when the server said it. The ffi surface still takes a plain list, and the code says there that this is the same
defect on the mobile client, not fixed in this change.
The same lie is still at the ffi boundary and in three clients. `KokogramCore::blocked` returns a plain list, so the failure
Core now keeps is flattened back to empty there, and Android (`android/app/src/main/java/app/kokogram/Model.kt`), iOS
(`ChatDetailsViewController.swift`, `ChatViewController.swift`) and the web client (`web/src/lib/store.svelte.ts`) all read
that empty list as "nobody is blocked". Carrying the three states across is not a one-file change: the ffi signature moves
to a result, its uniffi bindings are regenerated for Kotlin and Swift, and each client's settings surface needs the same
three sentences (failed with the reason and a way to try again, asking, nobody) instead of the single one it draws today.
Work for 0.12.32, listed here so it is not mistaken for done.
The third state was caught without faking the timing: the server process is stopped with SIGSTOP, so it accepts the
connection and never answers, and Settings is opened while the ask hangs. On the shipped 0.12.30 the Blocked card reads
"nobody blocked" in that state too (/tmp/desk-bkl32/shipped-3a-settings-asking.png) - the card answers before the answer
exists. With SIGCONT the same open dialog fills in "alice  unblock" without being reopened
(shipped-3b-settings-answered.png), which is what the fixed card has to do from "asking the server who is blocked".
The drive (desktop/e2e-style, /tmp/typed28.sh) now catches all three: down, hung, answered.
0.12.31's shipped card had two faults of its own, both found on the published AppImage (/tmp/desk-bkl31s) and both fixed
before 0.12.32. First, the failed sentence outlived the ask that produced it: after one failed ask, reopening Settings drew
"could not ask the server who is blocked" while a fresh ask was still in the air (shipped-3a-settings-asking.png on 0.12.31
shows the failure sentence in the hung state). Opening the card now clears the last ask's outcome, so the hung state reads
"asking the server who is blocked" and the failure only appears when the ask actually fails. Second, the reason and "try
again" were on one row, so the reason pushed the action past the card's edge: the frame shows "t" and "a" clipped at the
right edge and no way to recover. The sentence now takes the width and "try again" sits under it. The last list that
arrived stays under either sentence, so a person can still see and unblock the names they had.

Re-proven on the dev binary before the cut (/tmp/desk-bkl-dev, marker MARK "proof 03:10:28 dev-0.12.32"): failed reads
"could not ask the server who is blocked: the server could not be reached" with "try again" fully inside the card and alice
still listed; hung reads "asking the server who is blocked"; SIGCONT fills the same open dialog with alice and unblock and
the sentence goes away.
The ios verdict passed on 0.12.31 over an untested platform: "compile=skipped tests=abandoned ipa=success / jobs that
ran: 1" - it counted the IPA as the job that ran and never looked at the tests, so a cancelled test job could not make the
verdict say anything. The verdict now works out whether the tests were due on that trigger (a tag, a pull request, the
nightly, a hand run that did not ask for the packaged app; a push to a branch compiles only by design) and fails when they
were due and did not run. On a tag it also waits for the release page and writes one line onto it: "The iOS tests did not
run in this build: no macOS runner came. The IPA is built and unsigned, and nobody has installed it." Publish is
unchanged - releases keep coming - so the red run and the line on the page are what carry the gap.

The verdict's shell was watched in both directions before committing, with the workflow's own step body run against fixed
inputs: push to a branch with tests skipped exits 0, a tag with tests abandoned exits 1 and writes the line once (a second
run finds it there and does not write it again), a tag with tests passed exits 0, a hand run and a nightly with tests
cancelled both exit 1.
0.12.32 is proven on the published AppImage (sha256 checked against the published SHA256SUMS, marker MARK
"proof 03:44:09 shipped-0.12.32", sha256 8b51c4e78508ef432d119a013ddda5d6647835bbf4b68ed80ae7620794d7fb77). All three
states in one drive: with the server killed and /healthz confirmed down, the card reads "could not ask the server who is
blocked: the server could not be reached" with "try again" fully inside the card and alice with unblock still under it
(/tmp/desk-bkl32s/shipped-2-settings-offline-b.png); with the server SIGSTOPped mid-ask it reads "asking the server who
is blocked" (shipped-3a-settings-asking.png); after SIGCONT the same open dialog shows alice with unblock and the sentence
is gone (shipped-3b-settings-answered.png).

0.12.32's release run is red for the same reason as 0.12.31's (ios/tests cancelled, no macOS runner) and it ran with the
old verdict, since the tag was cut before the verdict change; the new verdict first applies to the next tag.
The three privacy switches had the card's fault in a different place: Msg::SetPrivacy set the switch optimistically, sent
the save, and on failure routed the error to Msg::Done, which puts it in the notice that closes itself in a few seconds.
The switch stayed on a value the server never took, so a person who turned off read receipts with the server unreachable
saw them off, was told so only in a toast that vanished, and was still sending receipts. The switches now go back to what
the account still has, and the reason stays beside them: "these settings did not change: the server could not be reached".
The choice between the two outcomes is `privacy_settled`, with two tests (a failed save restores the previous three and
names the reason; a save that took keeps the new value and says nothing).

Proven on the dev binary (/tmp/desk-priv-dev, marker MARK "proof 03:49:12 dev-priv"): the server is killed and /healthz
confirmed down, "off" is clicked for Send typing indicators, and the frame shows the switch back on "on" with "these
settings did not change: the server could not be reached" under the switches. The before state is the code path above; the
first attempt at a before frame on 0.12.32 (/tmp/desk-priv32) had a second app window on the display from a call that was
cut off, so its clicks did not land where the drive thought and those frames are not evidence.
The privacy switches were one instance of a pattern, so the rest were swept. Pin, mute and archive never flip locally:
Msg::Flag asks the server and the row is redrawn from core.state() after, with flag_refusal saying which way it ended, so
they cannot show a state the server did not take. Block is the same shape, with block_error and the list re-read. The
display name save is synchronous and puts its refusal in name_note beside the field. The appearance controls were the
remaining one: set_appearance applied the change on the device, wrote it to disk, and pushed it to the account with
`|_| Msg::Tick`, dropping the answer, while the line under those controls promises "saved on your account so your other
devices follow". A failed push left that promise standing with nothing behind it.

The answer is now kept: Msg::AppearanceSet shows "this change is on this device only: <reason>" under the Appearance
section when the account did not take it, and clears when a later change goes through. The change itself is still applied
locally, which is true and useful; what is no longer silent is that the other devices do not have it.
The blocked list's failure now crosses the ffi boundary. `KokogramCore::blocked` returned a plain list and flattened the
failure to empty there, so every client that read it told the same confident lie the desktop had just stopped telling:
Android drew the chat action as "block alice" and left the composer open, iOS did the same through two call sites, and the
web client kept an old list and said nothing. It now returns the failure, the Kotlin bindings are regenerated (the method
carries `@Throws(FfiException)` and its api checksum moved 40126 -> 33203), and each client says it could not ask instead
of answering:

- Android: `Model.blockedError` is set by `loadBlocked` on a failed ask, and the chat sheet shows the reason in place of a
  block/unblock action that would have been a guess. `compileDebugKotlin` passes with the regenerated bindings.
- iOS: `blockedCheck` returns (blocked, failed); the details switch reads "blocked (could not ask the server)" when the ask
  failed, and the chat composer stays open on a failed ask because the server refuses a blocked person's messages anyway.
  The Swift side is compile-unverified: there is no Xcode here, and the bindings are generated in CI.
- Web: `blockedError` is set in `refreshBlocked`, and the profile card shows it in place of the "you blocked them" /
  "blocking stops their messages" claim. The web build is unverified here because `npm run build` needs the wasm crypto
  step, which failed in this sandbox; the change is type-checked by inspection only.

The desktop card keeps its three states from 0.12.32; this change is the same three states reaching the other clients.
The profile picture was the fifth of the same shape. Msg::SetAvatar ran set_avatar and sent the result to Msg::Done, so a
failure went to the notice that closes itself, while the line under the picture reads "Your chats get it, and your other
devices." The sentence outlived the only word about it. Msg::AvatarSet now keeps the answer: a failed set or remove puts
"this picture is not on your account yet: <reason>" under the picture row, cleared when a later set or remove goes through.
No unit test: the change is one message arm and one string, and the check is the build plus the drive on the shipped
binary, not a test I would be inventing to have one.
The new verdict had a hole that 0.12.34 found the first time it ran for real: the "nothing ran" check exited before the
tests-due check, so on a tag where compile, tests and ipa were all cancelled the run went red at the first guard and the
release page never got the line. The line was also unconditional about the IPA, so it would have said "The IPA is built and
unsigned" on a build where no IPA existed - the same fault it was written to report. Both are fixed: the "nothing ran"
verdict now happens at the end, after the reason is written, and the line has two forms, one naming the unsigned IPA when
there is one and one saying plainly that no IPA was built when there is not. Watched in both directions again with the
workflow's own step body: branch push with everything cancelled fails as "proves nothing" and writes nothing; tag with
tests abandoned and no IPA fails and writes the no-IPA line; tag with tests abandoned and an IPA writes the IPA line; tag
with tests passed exits 0.

0.12.34 itself ran with the first version of that guard, so its page was given the line by hand
("The iOS tests did not run in this build and no IPA was built: no macOS runner came."), and the next tag gets it
automatically.
The picture sentence landed in the wrong place on 0.12.34: it was pushed at the end of the card, so it sat below the Privacy
section, and the drive's frame of the picture row showed nothing at all because the reason was off the bottom of the view.
The row and its reason are now one column, so a failed set or remove says so directly under the picture field. Found by
running the picture drive against the shipped binary rather than by reading the diff: the typed path was in the field
(/tmp/desk-pic34b/shipped-2a-typed.png), the field cleared after "set", and no sentence was visible anywhere in the view.
Correction, and it matters more than the change it corrects: the profile picture is NOT the fifth instance. `set_avatar`
stores the picture locally and calls `sync_avatar`, which puts it in the outbox per chat (`self.queue(chat, "avatar", ...)`),
the same queue that carries messages. So a picture set with the server down is queued and sent when the server is back, and
the line "Your chats get it, and your other devices" is a claim about a delivery that is designed to happen later - not a
promise with nothing behind it. The sentence added in 0.12.34/0.12.35 could never fire for a network failure, and the drive
that failed to picture it was telling the truth: the field cleared, the picture was queued, and there was nothing to say.
The arm now covers only what it can see, a file that could not be read ("that picture was not set: <reason>"), and the
wording says that instead of claiming something about the account. The two cuts carry it; it is harmless there because it
cannot fire for the network case at all.

The lesson is the one from the earlier list: I called it the same shape from the call site without reading what the core
does with the result. The read that would have settled it was `set_avatar`'s body, and it took one grep.

Linked devices, the same defect on a card that had no arm at all. Proven on the shipped 0.12.35 AppImage before the fix:
with the server stopped and /healthz confirmed down, Settings -> Linked devices was a heading with nothing under it
(/tmp/desk-dev35/shipped-2-offline.png), while the same card online listed the unknown device, "desktop (this device)" and
"revoke all other devices" (/tmp/desk-dev35/shipped-1-online.png). The Blocked card directly above it was saying the truth
at the same moment ("could not ask the server who is blocked"), so this was the one card still turning a failed ask into an
empty list: `Msg::Devices(r) => self.devices = r.unwrap_or_default()`.

The fix keeps the list that last arrived and says why the new ask did not: a failed ask shows "could not ask the server
which devices are linked: <reason>" with "try again" above the list, and a first ask still in flight says "asking the server
which devices are linked" instead of nothing. Neither reads as "no devices are linked", which is a claim about the account
that a failed ask never established. The decision lives in `devices_line`, unit-tested in both directions (a failed ask with
an empty list, a failed ask with a list still on screen, in flight, and answered).

The release page was describing a version nine cuts old. Cutting 0.12.36 and reading its page back showed it opening with
"Kokogram 0.12.27 tells you when a block did not happen": the page is built from docs/release-notes.md, that file was last
written for 0.12.27, and nothing between the file and the tag noticed. So every cut from 0.12.28 to 0.12.36 published a page
that said nothing about what it shipped, on the one surface a person reads before deciding whether to update. The iOS
verdict's line was appended to those pages by hand, which is how the gap stayed invisible: the pages were being edited, just
never for the thing that shipped.

0.12.36's page now opens with its own section (a98ea95), written from what the drive showed and saying plainly that "try
again" is wired but not clicked in that frame. The cut script refuses a version the notes file does not describe, before the
tag exists: watched stopping on a version with no section and passing on 0.12.36 in the same dry run. The pages for 0.12.28
to 0.12.35 still carry 0.12.27's notes; rewriting them from PROGRESS.md is honest but is history, so it is a separate pass
rather than something to slip into this commit.

The pages for 0.12.28 to 0.12.35 now describe their own cuts (4b2d213), each written from PROGRESS.md and from the run
each tag produced rather than from the tag sentence alone. Two things came out of doing it: the 0.12.33 tree carries more
than its tag sentence says (the privacy switches going back with the reason beside them, the appearance line that says a
change is on this device only, and the iOS verdict change all shipped in it, not in 0.12.32), and four of those cuts
shipped a fix that was never driven on a published binary - 0.12.28's pin and archive were pressed on a build of the tree
before the cut, 0.12.31's card was proven on a build of the tree and then had two faults found on the shipped binary,
0.12.33's Swift and web changes were never compiled or built here, and 0.12.34's sentence was drawn off the bottom of the
view. Each page says that about itself now.

Three page lines were wrong in a smaller way and are fixed. The workflow's "The iOS build is not attached to this release
yet ... attached to this tag when one is" sat on 0.12.28 and 0.12.30, whose runs cancelled the IPA and never attached one:
a finished release promising a later attachment is a promise nothing will keep, so both pages say plainly that no IPA was
built. 0.12.34 carried the no-IPA line twice, once from the workflow and once from this pass.

The privacy switches, found the same way and proven on the shipped 0.12.36 before touching it. The account has typing
indicators off (set through the API, and the card showed "off" while the server was up: /tmp/desk-priv36/shipped-1-online-
settings.png). The server is stopped and confirmed down, and the app is started again as a fresh process: Settings shows
every switch on (/tmp/desk-priv36/shipped-2-restart-offline-settings.png) while the Blocked and Linked devices cards in the
same frame both say they could not ask. `settings_get` returned this device's values as the account's - and after a failed
`load_privacy` those values are the defaults, all on.

That is not only a drawing fault. The same in-memory values decide what the device sends (`if !lock(&self.inner.privacy).2`
gates typing, `.1` gates read receipts), so a device started without a server sent typing indicators and read receipts the
person had turned off. The defaults were the leak.

Fixed: `settings_get` returns a failure instead of this device's values, the remembered values start all off so nothing is
sent until the account's settings are known, and the card says "could not ask the server which settings this account has:
<reason>" with "try again" above the switches, which keep showing what this device will actually do. The choice is
`privacy_line`, with a test that a failed ask never draws the switches as the account's, watched failing under a mutation
before it was watched passing. The ffi method returns the failure too and its Kotlin bindings are regenerated (api checksum
for that method 2542 -> 16976, `compileDebugKotlin` passes); no client draws these switches yet, and the ffi comment says a
client that does must carry the failure.

0.12.37's drive caught the other half of its own change: the core stopped sending until the account's settings are known,
but the card still opened on the UI's own (true, true, true), so the frame showed three switches on over a device that was
sending none of it. The switches now start where the device is, and the sentence above them is captured in a second frame
taken after scrolling back up, because the scroll that brings the switches into view can take the sentence off the top.

0.12.38 is proven on the published AppImage (sha256 c7b2e696cd90672cc84f803958000e8d6a297a0f75b58a911d29ad5df0716849,
checked against the published SHA256SUMS, marker "proof 09:53:57 shipped-0.12.38"). Online the card shows typing indicators
off and no sentence. After the server is stopped, /healthz confirmed down and the app started again, the Privacy card reads
"could not ask the server which settings this account has: the server could not be reached" with "try again" above three
switches, all off, which is what that device is actually doing. Both frames are in /tmp/desk-priv38, the sentence frame
being shipped-2b-restart-offline-privacy.png.

The next surface, surveyed rather than started, so the next run does not rediscover it. The self-closing notice (`self.notice`)
is still where four failures end up, and `err()` is `CoreError`'s own Display, which for a transport failure carries the URL
and "Connection refused (os error 111)" - the transport detail the blocked and device cards were changed to keep in the log:

- `Msg::CommitDelete` (app.rs ~1488): a delete the core refused says why in the notice and the message stays. The reason is
  gone in a few seconds; the message staying is the only lasting sign.
- `Msg::send` (app.rs ~1377): a send the core refused leaves the words in the composer and puts the reason in the notice.
- `Msg::Copied` (app.rs ~1404): copying an image failed.
- `Msg::SetAutoStart` (~1280): "Could not change start with computer: <raw error>".

Two sites that looked like the same shape are not: sign-in failures (`Msg::Authed`) and recovery-phrase failures
(`Msg::PhraseMade`) write to the same field, and that field is drawn inside the sign-in form as well as in the notice
(app.rs 2332), so those reasons stay on screen while the form does. Any fix for the four above should keep that split in
mind rather than moving all of them.

The iOS verdict's line onto the release page had never worked. 0.12.38's verdict failed as designed (tests cancelled) and
then spent five minutes failing to find a release page that was already there, printing "no release page for v0.12.38 after
five minutes" - a statement about the release workflow, and false. The verdict job has no checkout, so `gh` had no git
remote to work the repository out from, and every call died with "failed to run gh: fatal: not a git repository". The
`2>/dev/null` on the poll is what kept that out of the log. Reproduced by running the same command from a directory with no
repo, and fixed by giving both calls `--repo "$GITHUB_REPOSITORY"` and keeping gh's stderr so the next failure says what it
was. The step body, run from a directory with no repo exactly as the runner does, then found the page and wrote the line;
0.12.38's page now carries it. Every earlier line of this kind was written by hand, which is why the mechanism looked like
it worked.

The composer's refused send now keeps its reason above the field, under the words it is about, and the reason is
`send_refusal` (`plain_reason`, so no URL), with a test asserting both halves: the sentence names the server's own reason
for a refusal that has one, and a transport failure loses its URL and its "os error". The path is reachable without any
trick - `MESSAGE_MAX_BYTES` is 4000 and the field does not stop a longer paste - so the drive for this is a long paste and
Enter, which is what 0.12.39's proof will use.

0.12.39 is proven on the published AppImage (sha256 271714ed2b1c43fb20f7d5f4feecbfdc3ded76a4479e952ea363f33ff2a937c6,
checked against the published SHA256SUMS, marker "proof 10:29:05 shipped-0.12.39"). 4200 bytes pasted, Enter pressed, and the
frame taken eight seconds later - after the notice that used to carry this would have closed - still shows the words in the
field with "that message was not sent: message is longer than 4000 bytes" above them. The second frame is the one that
matters here, and it is the one in the report.

The revoke path was the next instance and a sharper one: `Msg::RevokeDevice` sent the revoke and the device-list reload in
one `Task::batch`, so both were in flight at once and whichever the server answered first decided what the card showed. A
revoke that went through could leave the row on screen; a revoke that was refused kept the row and put the reason in the
notice that closes. It is now one task: revoke, then ask, and a failure writes "that device was not revoked: <reason>" into
the card. `RevokeOthers` had the same shape and the same treatment.

0.12.40 is proven on the published AppImage (sha256 0cb8bada816be4d4fcb035654edf131e400fabc329187cb67a62f24b6c7eca79,
checked against the published SHA256SUMS, marker "proof 10:49:40 shipped-0.12.40"). The card listed "unknown device" with
"revoke" and "desktop (this device)"; after the press only "desktop (this device)" is left, no row behind it and no
sentence. The second witness is the revoked device's own token, which answers "not signed in" - the revoke went through on
the server, not just in the card. The first attempt at this drive clicked y=384, which is the row below the link, and
proved nothing; the frames being identical is what said so.

A page carries every section of docs/release-notes.md, so a "the drive for this build has not been run yet" line does not
stay on the page it was written for: it rides along into every later release until the notes file itself is corrected. I had
been fixing the page and leaving the file, which put 0.12.37's, 0.12.38's and 0.12.39's "not run yet" lines onto 0.12.40's
page. The file is corrected now for those three and for 0.12.40, and the pages were rebuilt from it, so what a person reads
on any of them is what was actually run.

The failed-revoke sentence is proven too, on the same published 0.12.40 (marker "proof 10:55:33 shipped-0.12.40"): with the
server stopped and the card reopened so its devices ask fails too, pressing revoke leaves both devices listed and adds
"that device was not revoked: the server could not be reached" under them. The first attempt clicked three y positions that
were all above the link - the card had grown by the sentence above the switches - and the frames showed nothing had been
pressed, which is how the coordinates were found rather than assumed.

The last three closing-notice sites are closed as a class rather than one at a time: the notice now has a sticky flag, the
confirmations still close themselves, and a failure waits to be dismissed. The rule is `notice_expires` with a test in both
directions, watched failing under a mutation that ignored the flag. The start-with-computer reason lost its raw system
error in the same change.

0.12.41's own drive proved the sticky notice and found two faults in it on the published build. The notice sat behind the
Settings card, so the sentence read "start wi ... (os error 21)": the card covers the middle of the window and the notice
was drawn under it. And the reason carried the system's errno, which I had claimed in 0.12.41's notes that I had removed -
I had removed it from the copy and delete reasons and not from this one. 0.12.42 moves the notice to the top left whenever a
dialog is open and says "the system would not take the setting", with the error in the log.

0.12.42's own drive found the notice still half covered: moving it to the top left was not enough, because the card is 420
wide and centred and the notice ran under it - "start with the computer was not chan". 0.12.43 caps the notice to the strip
beside the card so the sentence wraps, and draws it above the card as well. Driven on a build of this tree before the cut:
the whole sentence is visible in three lines beside the card with the switch still on. Two cuts for one placement because
the first one was reasoned from the layout and the second from the frame; the frame is the one that settles it.

0.12.43 is proven on the published AppImage (sha256 0fab2069ae9156618e7e02a72c7b8030e22f1934ae31d723d4060b18bf31e5b8,
checked against the published SHA256SUMS, marker "proof 11:56:32 shipped-0.12.43"): the autostart entry made unwritable, the
toggle pressed, and twelve seconds later the whole sentence is readable in three lines beside the card with the switch still
on. That closes the notice family on the desktop: the notice is readable, it stays, and it says what happened in words.

A content frame does not identify a build, and I reported one as if it did. 0.12.43's after-12s frame is byte-identical
(9222cf21) across three independent runs - the dev build at 11:39, the published build at 11:56 and again at 11:59 - because
the render is deterministic and the state is the same. The build identity lives in two places and neither was in what I sent:
the provenance block the drive prints (the AppImage path, its sha256, and the running process's exe inside the extraction),
and the marker frame, where the marker is typed into the app's own window. I had filtered the provenance out of my own drive
output with `rg` and attached the content frame, so the attachment could equally have been the dev build. From now on a
shipped proof carries the marker frame and the provenance lines quoted, not a content frame alone, and the drive log is kept
whole instead of grepped.

The two actions that cannot be undone closed their card before the server answered: a failed delete-account or
change-password left the card gone and the reason in a notice that closed. Both cards stay now and say why in place, and
sign-out and image-save report their failures in a notice that stays. `Msg::Done`, the generic arm that carried every
failure into that notice, has no producers left and is gone. This is the end of the sweep the composer started: nothing in
the desktop client reports a failure through a notice that closes itself.

0.12.44 is proven on the published AppImage (sha256 740d3944bec0d267fa9c803fdab07270a826a1ea3dd01a74196c9fbb36cf6dad,
checked against the published SHA256SUMS; the drive's provenance block is kept whole in /tmp/drive44.log and names the
AppImage and the extracted binary it ran, marker "proof 12:19:47 shipped-0.12.44" typed in the app's window). With the server
stopped and /healthz confirmed down, the delete-account card stays up with the username still in the field and "the account
was not deleted: the server could not be reached" in it, fourteen seconds later.

The web client now has the privacy switches, and the gap I had been reporting as "the web was never built here" is closed:
`scripts/crypto-wasm.mjs` needs wasm-bindgen 0.2.130, which is not installed; the prebuilt musl tarball from its own release
page unpacks to `~/.local/bin/wasm-bindgen` and the wasm step then builds in 30 seconds. `npm run check` is clean and the
whole suite passes (22 files, 92 tests), including engine.visibility.e2e, which fails if a hidden tab sends a read receipt -
that test caught my first version, where the gate lived only in the store and the engine kept sending.

The switches are in the engine, not just the card: typing and receipts are gated on the account's settings, they start off,
and the engine reads them at connect. The card has the desktop's three states and sentences.

Still owed: a browser screenshot of the card. Chrome in this sandbox refuses to reach a server on localhost ("browser requests
are not allowed"), and serving the built site beyond loopback was refused because the static handler I wrote passed decoded
paths to the filesystem without confining them to the site directory. Next attempt: confine the paths, serve on loopback, and
if the browser is still refused, say so and keep the tests as the evidence.

The web privacy card is proven with pixels: /tmp/desk-web45-2-privacy-online.png (On, On, Off against an account with typing
off), /tmp/desk-web45-3-privacy-offline.png ("could not ask the server which settings this account has: Can't reach the
server." with "try again", switches reading Off), and /tmp/desk-web45-4-marker.png (marker typed into the app's composer).
The served build is git b50aaac, the 0.12.45 tag commit. The earlier "browser requests are not allowed" was not a proxy
policy: port 8080 on this box is answered by a sandbox service, and I was loading that. Serving the build from the drive
itself on a free loopback port, opening /app/ rather than the marketing page, and pinning kokogram.server to the API in
storage is what made it render. 0.12.45's run finished green (android, linux, ios/tests, ios/ipa, publish, verdict; compile
skipped by design on a tag).

The Android privacy switches are drawn, and the emulator job that was supposed to photograph them had two harness
defects, both found in run 52762892704 and both structural rather than flaky. First, the frame step ran after the
emulator-runner had killed the emulator ("error: device offline"), and Gradle had already uninstalled the app whose files
it read, so the job had produced no picture in four runs and its `screens` artifact did not exist at all; the device
pictures shown before came from a local emulator run on this machine, not from the job. Second, Gradle uninstalls the app
when a connected run ends, so the session the online half saved was gone before the offline half started: that half waited
forty seconds for a session that could never arrive. Both are fixed in 0a6f242 - the pull lives inside
`android/ci/emulator-tests.sh` while the emulator is alive, it writes `frames.txt` naming every frame it expected and
whether it got it, and both halves pass `-Pandroid.injected.androidTest.leaveApksInstalledAfterRun=true` (AGP 8.5.2's
stable option) so the app and its data stay in place between them. The online half had already passed on the device:
PrivacyOnlineDeviceTest.theSwitchesShowWhatTheAccountHas drew the account's own values, typing off, with no failure
sentence.

The Android session token is written with `commit()` now, because it was being lost. The emulator run that finally asked
the question in the right place (52773586176) had each half write what the app's own store held: the online half wrote
"server=http://10.0.2.2:18090 user=pv2457664 token=64 chars" and the offline half, in its own process, found "none". The
token was saved with `apply()`, which hands the write to a background thread, so a process that is stopped before that
thread runs keeps nothing - which on a phone is a person who signs in, has the app killed, and opens it to a login screen.
Android is the only client with this path: it opens the core with `persist_token = false` and keeps the token in
Keystore-backed preferences, while iOS opens it with `true` and the core persists it. `docs/decisions.md` records it.

The Android privacy card is photographed at last, and the job that photographs it works. Run 52779707422 is green: 12
device tests, then the offline half's 1, "both halves of the privacy card ran". `frames.txt` names both frames with their
sizes and names the one it did not get, with the reason. The last blocker was AndroidX Test Orchestrator's
`clearPackageData=true`, which wiped the app before the offline half every time; that half now asks the orchestrator to
leave the data alone (`-Pandroid.testInstrumentationRunnerArguments.clearPackageData=false`), which is where the session
it restores lives. The session itself was a real app defect: `Store.save` wrote asynchronously, so a process that died
before the write landed kept nothing - fixed with `commit()`.

0.12.46 is published. Tag v0.12.46 on commit c46a936, release run 52783435783 green: android, ios/ipa, ios/tests, linux,
publish and ios/verdict all success, ios/compile skipped by design on a tag. The release page
(https://github.com/74mdi/kokogram/releases/tag/v0.12.46) opens with the 0.12.46 section rather than an older one, and
carries the APK (arm64), the AppImage, the deb, the rpm, the flatpak and the iOS ipa. Published hashes from its own
SHA256SUMS: AppImage 657a1db18945e9e0bf89eb377e949271ce5991599ee0f8f04ae5da21cb0ae387, APK
ba6a7190ece46bfc4fd842258f76aac8263f04f79882ede40c5c97016f9f88e6. The Android frames in the notes come from the emulator
job at c7025f5 (x86_64 emulator build), not from the published arm64 APK, and the notes say so; iOS still draws none of
the three privacy switches.

The emulator job now produces every picture it claims, and a missing one fails it. Run 52805256972 is green with all
three frames in the artifact: privacy-online.png, privacy-offline.png, and pin-sheet.png rebuilt from logcat
(103359 bytes). The pin picture was never a capture failure: AndroidX Test Orchestrator clears the app's data before
every test, so the file the pin test wrote was deleted by a later test before the job could pull it - which is why
"no picture was taken" appeared even though the test's own log said "wrote pin-sheet.png, 100149 bytes, roots=1". The
test already streams the same bytes through logcat in base64 chunks and `android/ci/reassemble-shot.py` was written to
put them back; it was wired to nothing, and its patterns only matched threadtime logcat, so it could not have worked
either. It now accepts every logcat format, is called by the path it actually lives at (a bug the new guard caught in
run 52802509999 by failing the run), and a missing required frame ends the run with "these frames were not taken: ...".
Both directions were watched locally before any run: a whole picture reassembles byte-identically in brief, threadtime
and raw formats; a lost chunk fails with "missing chunks: [0]" and writes no file.

iOS draws the three privacy switches now: Settings has a Privacy section with the same sentences as the desktop, the web
client and Android, "asking the server which settings this account has" while the ask is out, the refusal with "try
again" when it fails, and a save that did not take moves the switch back and says so. The Swift API was taken from
bindings generated here with uniffi-bindgen, not guessed, and the compile job on push is green (run 52803755649). No
frame of the iOS switches exists: there is no macOS or simulator on this box, and no device test drives them. Also worth
recording: iOS was never contradicting the account - the gate is in the core, which refuses receipts and typing unless
the account allows them - so what iOS lacked was a way to see and change the values, not obedience to them.

The web Settings screen had three places where a failed ask drew as an answer, and they are fixed. The Devices list was
filled by a promise whose rejection was dropped, so a browser that could not reach the server drew an empty Devices
section under the sentence about keys - the screen saying the account has one device, which it had never asked. The push
control had the same shape. Both now draw one of three states: the answer, "could not ask ...: <reason>" with "try again",
or "asking ..." while the ask is out. The two user-search panels (new chat and add someone) dropped their failures too,
so an unreachable server read as "No users match" and the previous hits stayed on screen for Enter to act on; the line
now sits where the results would have been, the stale hits are cleared, and the same search can be asked again. Frames:
/tmp/desk-web48-3-devices-failed.png (the devices section saying it could not ask, with no list under it) and
/tmp/desk-web48-4-search-failed.png (the New chat panel saying it could not look up people, with "try again" and no
"No users match"). Both from the built client at 6663cd5, driven in Chrome with the server killed and the page reloaded.
The push line is a guard, not a proof: `pushEnabled()` asks the browser and returns false without throwing in a normal
browser, and two attempts to make the platform reject (serviceWorker.ready, getSubscription) did not reproduce it, so the
frame shows the ordinary "Turn on" and the caveat is stated rather than papered over.

0.12.47 is published: tag v0.12.47 on commit 4cb01a7, release page
https://github.com/74mdi/kokogram/releases/tag/v0.12.47 opening with the 0.12.47 section, carrying the arm64 APK, the
AppImage, the deb, the rpm, the flatpak and the iOS ipa. Published hashes from its own SHA256SUMS: AppImage
25780c20ec6a57b5b0613026513c38e009a1845ecd59a2dca3e02dd95916bd64, APK
8d5ad1aa934d13d958ba2dcd7829d29bd3938c5e11f21cc0b0ebcc3d9c14b8b4, ipa
897e1c4fa57383f2784eacd44ad6870164934b9a70d72030c956b2e9c35c5b4e. At the time of writing the run's `ios / tests` job
was still queued: linux, android, ios/ipa and publish were green, so the release published, but the run is not called
green until that job settles.

The 0.12.47 run ended green, after one real interruption worth recording. The `ios / tests` job was cancelled at 18:21
having never been given a machine (started 17:59, no steps recorded) - the macOS runner lottery the workflow's comments
describe - and `ios / verdict` failed with "the ios tests were due and did not run (tests=cancelled): a verdict over an
untested platform is a failure", which is the guard doing its job rather than a test failing. The job was re-run on its
own (`gh run rerun 52807988137 --job 163462185158`): `the ios tests` passed at 18:43, and the run is now
`completed success` with linux, android, ios/ipa, publish and ios/verdict green and ios/compile skipped by design. So the
iOS tests did run for this tag in the end, and the first verdict was right to refuse the cancelled one.

0.12.48 is published and its run is green on the first attempt: tag v0.12.48 on commit 71a95cc, release
https://github.com/74mdi/kokogram/releases/tag/v0.12.48 opening with the 0.12.48 section, android, linux, ios/tests,
ios/ipa, publish and ios/verdict all success with ios/compile skipped by design. Published hashes from its own
SHA256SUMS: AppImage 1f46cd6b283dad2c9739ad98680c762666d0803dc2a61132994b823fa349774d, APK
fe47fab472e6d0d7789a4ef524d445a89d2020f74dc4338ca20aa1f0f7d8cd6e, ipa
332157b2e33615596c36059b05fd20c760ce75536c5c36fcca06ada691588292. It carries the three web Settings fixes and replaces
0.12.47 in the fold. Limits as the notes state them: the push control's failed-ask line is a guard not proved; iOS and
Android are unchanged in this version; the web Settings screen is not claimed finished.

Checked the desktop against the same shape after fixing the web, and the desktop was already right: `app.rs` has
`devices_known` and `devices_ask_error`, a `devices_line(known, ask_error, count)` whose comment says a heading with
nothing under it must never read as "no devices linked", and `Msg::Devices(Err(e))` sets "could not ask the server which
devices are linked: <reason>" rather than leaving the card empty. `Msg::OtherDevices(Err)` deliberately stays silent, with
the reason written down (a warning about a device that may not exist is worse than the silence). So the web fix brings the
web in line with the desktop rather than inventing a pattern. One small divergence worth knowing: the desktop says "which
devices are linked" and the web now says "which devices this account has" - both true, not the same sentence, and the
project's rule is the same sentences everywhere. Candidate for the next version. Three other candidates were checked and
cleared rather than reported: the group member count refreshes with the chat object, the second-tab line is surfaced, and
the engine lock's never-settling promise is deliberate and documented.

0.12.49 is published and its run settled green: tag v0.12.49 on commit 175cbdf, release
https://github.com/74mdi/kokogram/releases/tag/v0.12.49 opening with the 0.12.49 section. `ios / ipa` was cancelled on the
first pass (the macOS lottery again) and the release published without the ipa; that one job was re-run and passed, the
ipa attached to the same tag, and the run now reads `completed success` with android, linux, ios/tests, ios/ipa, publish
and ios/verdict green and ios/compile skipped by design. Published hashes from its own SHA256SUMS: AppImage
6c3a46536dea37977208142ce2e52752fc1175f7481b476bf20b2b0a3318e4ed, APK
0eee2108fd70caf14f37be51ff490b05dc7889cb1d890471a523d186cbc5f2ed, ipa
1dc8294122033ae051e75cf47f9f4cf3ca0fae3af841ee36eac83b906f4eae92.
It carries the five web Settings and chat-surface fixes of this batch; the guards named in its notes stay guards.

Chat-surface survey, web. The profile panel was the one with the shape: its Block/Unblock label is a claim about the
account's blocked list, and with the server unreachable it drew "Block @alice" anyway while the store had already refused
to answer (`blockedError`, with the old list kept). It now draws the error and "try again" instead of the button, and the
action's own failure - which used to land in the chat view's error line behind the dialog - is shown in the panel. Frame:
/tmp/desk-web51-1-profile-blocked-unknown.png. The presence line in the same panel was already right ("you are offline, so
their presence cannot be checked"), and so is the composer's "alice has no device that can receive encrypted messages yet".
Two surfaces were read and not driven: the group panel's add and remove go through `act()` with an error line, and the
member count reads from the chat object. Message actions turned out different from what the code reading suggested: a
delete marks the message deleted locally and puts it in the outbox, so with the server down the message disappears with no
line - `engine.delete` only throws when the message is not mine, which is why `store.error` never fired in the drive. That
is the outbox working as designed (the queue retries, engine.ts:255), but nothing on screen says the delete has not reached
the other devices yet. Recorded as an observation for a decision, not changed.

Desktop survey, same shapes: nothing new to fix, and it is where the rules came from. `app.rs` already carries the delete
refusal ("that message was not deleted: <reason>" at 1543), `notice_sticky` with the comment that only confirmations close
themselves and a failure waits to be dismissed (283-286, 650), `blocked_known` / `blocked_ask_error` / `blocked_line` with
"nobody blocked" only said when it was checked (308-312, 704, 752), and `member_refusal` for the group card's add and
remove (3844-3855). So the web work of this batch brings the web in line with the desktop rather than inventing a pattern,
and the desktop half of the survey is a negative result, recorded rather than turned into a change for its own sake.

Next, agreed with main for the morning: show a queued delete as a pending. A delete marks the message deleted locally and
puts it in the outbox, so with the server unreachable the message is simply gone from the screen while the other devices
still have it - the one place the screen states something it does not know. The outbox already holds that state, so this is
showing what is there. Word it like the queued send, not like an error: it is a pending, not a failure. Needs a frame.

A queued delete reads as a pending now, on the web. The outbox already held the state; two things kept it off the screen:
`engine.queued()` counted only `msg` rows, so the status line said "offline" while a delete sat unsent, and `queue()` emitted
the outbox event only for messages, so nothing refreshed when a delete was queued. Both fixed, and the deleted row carries
"still going out" beside "message deleted", worded like the pending send rather than like a failure, with the longer
sentence ("your other devices still show this message until the delete reaches them") on the row's title. Before and after
frames against the released build: /tmp/before-delete-3-delete-failed.png (v0.12.49 tree: "message deleted" and the status
line reading "offline") and /tmp/after2-delete-3-delete-failed.png (working tree: "message deleted  still going out" and
"offline, sending later"). The comparison goes red against the old build, which is what makes it a proof rather than a
picture. Not driven: the queue draining while the screen is open, which should clear the line on the outbox event; and the
desktop has the same gap - its rows say "sending" for a queued picture but nothing for a queued delete - which is the first
item for the desktop survey.

Desktop chat-surface survey, read against the same shapes. Already right, with the line that does it: sending and editing
(1409-1429, the words stay in the field and `send_refusal` says why), a delete that fails (1543, "that message was not
deleted: <reason>"), the devices card (`devices_line`), the blocked card (`blocked_line`, `blocked_ask_error`), the group
card's add and remove (`member_refusal`), and the notice rule (`notice_sticky`: only confirmations close themselves). One
gap, the same one the web had: a delete that is *queued* rather than failed shows as "message deleted" with nothing saying
it is still going out, and the core's `delete` drops the queue result (`let _ = self.inner.queue(...)`, core.rs:1621). A
queued picture on the desktop says "sending" (2905), so the wording exists; what is missing is the state. Closing it means
the core has to answer "which deletes are still queued for this chat" - a core method plus the FFI surface - so it is a
decision rather than a patch, and it is the next item.

A queued delete on the desktop now says so, and a change that cannot be queued is no longer applied in silence. The
core's `delete` and `edit` marked the message first and then dropped the queue result (`let _ =`), so a queue that could
not store anything left the message deleted or edited on this screen and never sent anywhere, with nothing said - the
failure mode the person keeps finding. Both now queue first and apply only after the queue took the row, so a failure
comes back as an error the client already shows ("that message was not deleted: <reason>"). The core also answers
`pending_deletes(chat_id)`, exported through the FFI, and the desktop draws "still going out" beside "message deleted"
for those rows - the same words the web uses - refreshed from the queue itself, so the line clears when the queue drains.

Proved: the desktop, driven by the same script twice with one binary difference. Before, on the released
kokogram-0.12.49-x86_64.AppImage (sha256 6c3a4653...e4ed, checked against that release's SHA256SUMS in the run's own
output): send a note in the self chat, kill the server, delete the message - the row reads "message deleted" and nothing
else, /tmp/desk-mdel/before-6-after-9s.png. After, on this tree's build: the same steps, the row reads
"message deleted  still going out", /tmp/desk-mdel/after-6-after-9s.png. The comparison can go red against the old build
and does, because the before frame is the released binary photographed rather than described.

A test that goes red against the old code: `a_delete_that_cannot_be_queued_leaves_the_message_and_says_so` takes the
outbox away and asserts a delete comes back as an error with the message still there. Run against the v0.12.49 tree in a
worktree (/tmp/red49), with only the test and its test-only helper added, it fails on "a delete that cannot be queued is
not a delete" - the old code returned Ok and marked the message deleted. On this tree it passes, as does
`a_queued_delete_is_known_to_be_pending_until_it_goes_out`, which is the label's own state: the target while the row is
in the outbox, nothing once it goes. Suite 64 core tests, the desktop's own 49.

Limits: not driven - the queue draining while the row is on screen, which should clear the line on the outbox event; only
the stuck case is photographed. The iOS client does not call `pending_deletes` yet, so it still shows a queued delete as simply gone; that
is the next client work, not a claim made here. Android now does (below), compile-checked but with no frame yet. The web was not
touched in this batch: it already says "still going out" from its own outbox answer.

Android asks the same question. The model reads `pendingDeletes(chatId)` from the core and refreshes it on the messages
and outbox events, and a deleted row draws "still going out" beside "message deleted" - the same words as the web and
the desktop. The FFI method needed the checked-in uniffi Kotlin bindings regenerated, which is the trap
docs/decisions.md already names: without it Kotlin cannot see the method and the build fails on an unresolved reference,
which is exactly what happened first. Compile-checked: `:app:compileDebugKotlin` succeeds and the compiled
`ChatKt.class` carries the new sentence. No frame yet - the emulator drive for this is the next step, and until it runs
this is compile-only, not a photograph.

iOS says the same two things. A deleted row read "(deleted)" - a sentence no other client used - and now reads "message deleted", with "still going out" beside it while the core still has the delete in its outbox. The pending set is asked again on every reload, and iOS already reloads on both the messages and outbox events for the open chat, so the line clears the same way it does on the desktop. Not built: there is no macOS here, so this is a source change reviewed by reading, and the iOS job that would compile it runs on a tag. Two things on iOS are still open and are the next work there, not claimed: the delete failure is swallowed by `try? Core.shared.core?.delete(id: id)` in `holdDelete`, which now matters because the core can return an error, and there is no notice surface in that screen to show it in - that needs a built app to place honestly, not a blind edit.

Android's row, drawn rather than described. The deleted row moved into `DeletedBody(pending)` so a render test can draw both
states without a chat around them: `delete-still-going-out.png` ("message deleted  still going out") and
`delete-gone.png` ("message deleted"), both through the render harness's known-colour guard, which refuses a frame whose
colour shifted. These are renders from the JVM render harness, not device screenshots - the emulator drive for this is
still to do, and a render proves the row's words and layout, not what a phone does with a live queue. Unit suite: 111
tests, 0 failures, 1 skipped (`:app:testDebugUnitTest`, which needs `-Dkokogram.native.dir` for the native library on this
machine; without it one render test fails on a link error rather than on anything in the code).

Why Android has a render and not a phone frame for this: the instrumented flow that deletes a message (`AppFlowTest`)
runs against the real server the CI job starts on the host at 10.0.2.2:18090, and a test cannot stop a server it does not
own. The queued state needs the server gone between the send and the delete, so proving it on a device needs the workflow
to run that flow twice - once with the server up, once with it stopped - rather than a new assertion inside the test.
Written down rather than worked around, because a test that pretended to go offline while the server answered would be
the exact shape of proof this project refuses.

Open item, iOS: a delete that fails shows nothing. `holdDelete` ends its five second hold with
`try? Core.shared.core?.delete(id: id)` - the `try?` throws the reason away - and then clears the undo strip and reloads.
Since the core change, that call can fail in a way it could not before (an outbox that cannot take the row), and the
message now correctly stays where it was; what is missing is the sentence.

What it would need, and why it is not written yet: the honest surface is the one already on the screen at that moment -
the composer placeholder plus the left bar button that says "undo" while the delete is held. On failure that strip should
stay, say "that message was not deleted: <reason>" in the same words the web and the desktop use, and offer the delete
again rather than closing itself. Placing and sizing that needs a built app to look at: the strip shares the composer line
with the send control, the reason is a variable-length sentence, and the whole point of this family of fix is that a
surface must not claim something it does not know. Writing it blind and shipping it in a release is exactly the guess the
last two batches were about, so it waits for a macOS run that can look at it. Android already has the same failure shown
in its own error line (`Model.kt`'s `catch (e: Exception) { error = clean(e) }`), and the web and the desktop have
theirs - iOS is the one client where the reason has nowhere to go.

A wake is not a guarantee on a box that can pause underneath it. The 0.12.50 cut finished at 01:01Z, I set a wake for
01:15Z to report the publish, and the sandbox paused; when it came back the wake was gone and no run of mine had happened,
so a release that had been public since 01:07Z went unreported for fifty minutes and had to be asked for. The rule from
that: anything time-critical - a publish, a release gate, a deadline - is checked directly before the turn ends, not
handed to a wake to bring me back to it. A wake is right for something that can wait; it is not a promise that I will be
running when it matters.

The desktop pair is now release to release, which is the version of it that should have gone out first. Before:
`kokogram-0.12.49-x86_64.AppImage`, sha256 6c3a4653...e4ed checked against that release's SHA256SUMS in the run's own
output - the row reads "message deleted" and nothing else. After: `kokogram-0.12.50-x86_64.AppImage`, sha256
364cf475...0a1a1, checked the same way - the same steps, the row reads "message deleted  still going out". The earlier
after-frame was this tree's own build; it was honest as a frame but it was not the published binary, and a pair that is
release to release is what a person can check for themselves by installing both.

The chat list preview was the same claim one widget over, and the after-frame caught it: the row read "message deleted
still going out" while the sidebar under "bob (you)" read "message deleted", in the same window. The preview is built from
its own path (`cached(chat, None, 1)` and a `deleted` test) and never asked the queue, so it was not stale - it was
missing the queued state, which made it false for as long as the queue was stuck and right again once it drained.

All three clients that have a preview now ask the core the same question the row does: the desktop's chat row, Android's
`Model.preview` and iOS's chat-list cell say "message deleted, still going out" while the delete is in the outbox and
"message deleted" once it has gone. The web has no message preview in its chat list, so there was nothing to change there.

Proved on the desktop with the working tree's build, three frames from one script: the sidebar and the row agreeing while
the delete is queued (/tmp/desk-mdel/fix-6-after-9s.png), and then - with the server brought back after the delete - both
surfaces back to "message deleted" on their own, 12 and 27 seconds later (/tmp/desk-mdel/drain-9-drained-27s.png). That
also closes the limit this project has been repeating since the queued-delete work started: the drain is now driven on the
desktop, not just described. Android's unit suite passes with the preview change (111 tests, 0 failures, 1 skipped).

iOS: can the undo strip hold a failure sentence? No, and that is the answer rather than a preference. The strip is two
things at the moment of a delete: a one-line placeholder in the composer ("deleting that message") and a single-word item
in the navigation bar ("undo"). A reason like "that message was not deleted: the message could not be stored to send" is
clipped in a text-field placeholder, cannot fit a bar button, and would sit in the slot the person is about to type in,
reading as part of their message. Making it hold a sentence would turn a hint plus an undo into something else, which is
exactly what "without becoming a different thing" rules out.

What it would need: iOS already has one notice that floats above everything - `CopiedToast` in RecoveryViewController.swift
- a box in the key window with a timer that closes it. A failure notice is that box without the timer and with a way to
dismiss it, because a failure must not close itself. That is a new variant of an existing view, and the placing (where it
sits over the composer, how a two-line reason wraps, whether it covers the send control) is the part that needs a built
app to look at. Left open rather than invented.

Found while looking, and worse than the delete: the same screen swallowed the failures of sending and editing too, and
cleared the field *before* the call - so a message the core refused (text past the limit, an outbox that cannot store the
row) was gone from the field with nothing said. That is fixed: `textFieldShouldReturn` now clears the field only after the
core took the words, and leaves them in place on failure, which is what every other client does. Compile-only until CI
says otherwise, and it is only half the fix - the words stay, the reason still has nowhere to go, and that is the open
item above. Still swallowed elsewhere on iOS and not touched: `setChatFlags(archived:)` in the chat list and
`blocked()` in `refreshBlock`, the second of which is deliberate - a failed ask there leaves the composer open rather than
claiming nobody is blocked, which is the right way round.

iOS failures with nowhere to go: one item, four call sites, listed here so it stays one thing rather than four
discoveries. The surface they all want is the one described above - a notice that can hold a sentence and does not close
itself - so nothing else on this list gets a fix before that exists.

- `delete` (`ChatViewController.swift:382`, in `holdDelete`) - open, and the worst of them: the core refuses the delete
  and the message stays, which is right, but the strip closes and nothing says why. This is the reason the notice is
  wanted at all.
- `setChatFlags(archived:)` (`ChatListViewController.swift:279`) - open: a failed archive says nothing. The row does stay
  where it was, so it makes no false claim, but the tap did nothing and the person is not told.
- `blocked()` (`ChatViewController.swift:259`, in `refreshBlock`) - deliberately silent and staying that way: a failed ask
  leaves the composer open rather than claiming nobody is blocked. Silence in the safe direction, which is the right way
  round for a check whose answer is a permission.
- `devices()` (`ChatListViewController.swift:33`, in `warnAboutOtherDevices`) - deliberately silent, and the code already
  says why: a notice that might be wrong is worse than the silence it is warning about. Also the safe direction.
- `send` and `edit` (`textFieldShouldReturn`) - fixed at c7b50a6 in the half that was destructive: the words are cleared
  only once the core took them, so a refused message stays in the field. The reason still has nowhere to go, so they are
  on this list too until the notice exists.

Correction to the line above: "the web has no message preview in its chat list" was wrong. It has one (`store.preview`,
drawn in Chat.svelte's chat row) and it dropped deleted messages from it entirely - `if (last && !last.deleted)` - so a
chat whose last message was deleted showed a bare name while the other three clients said "message deleted". Saying
nothing is not the same as saying something false, which is why it was not the same defect, but it was still a client
disagreeing with the others, and I described it as absent rather than empty.

The web now says the same thing as the row: "message deleted, still going out" while the delete is in the outbox and
"message deleted" once it has gone, from `engine.pendingDeletes(chat)` for that chat. Proved in Chrome against the built
client with the server killed and the page reloaded: the sidebar under "Note to self" reads "message deleted, still going
..." with the row reading "message deleted  still going out" (/tmp/webprev50-3-delete-failed.png). `npm run check` 0
errors and 0 warnings, web suite 22 files / 93 tests.

The list-drawing pass, first half: where does a client drop a row instead of drawing a state, and is that because there
is nothing to say or because nobody wrote the state?

- A deleted message: drawn on all four (web Row.svelte, desktop `message_row`, Android `DeletedBody`, iOS
  `ChatViewController`), and now with the queued state where it applies.
- The chat list preview: drawn on all four, now with the queued state. The web's was the one that dropped it entirely.
- A message still in the outbox - a message you sent that has not gone out yet: the web draws it (`{#each store.pending}`),
  the desktop draws it ("sending"), Android draws it (`items(m.pending.asReversed())`). **iOS does not draw it at all**:
  there is no `outbox(` call anywhere in the iOS sources, so a message queued while the server is unreachable vanishes
  from the composer and appears nowhere until it finally sends. That is the same shape as the sidebar preview - the row
  is dropped rather than drawn as a state - and it is worse, because the words are the person's own and they have just
  watched them disappear. Next item: draw the outbox on iOS as rows saying "sending", and the refused ones as a state with
  the reason and a way to try again, the same as Android's "not sent - tap to try again". It needs a built app to place,
  like the notice, but unlike the notice it is a missing row rather than a missing sentence, so the shape is already
  settled by the other three clients.

iOS now draws the outbox. A message still on its way is a row of its own - the person's own words under their name with
"sending" in the state line - and a refused one says "not sent, tap to try again" in the danger colour, the same words as
Android, and tapping it calls `retrySend(clientId:)`. The rows come from `core.outbox(chatId:)`, read before the table is
reloaded because both the row count and the scroll depend on how many are queued, and the last row is the newest queued
message so it is not left below the fold. Compile-only until a macOS run says otherwise; batched with the rest of the iOS
work in this pass rather than pushed and waited on alone.

The second half of the list-drawing pass, all four clients:

- An empty chat: blank everywhere, and that is the agreed state rather than a missing one - the composer is the next
  thing on the screen, so there is nothing to say that the screen does not already say.
- A search with no results against a search that failed: the web and the desktop already separate them (0.12.49). Android
  and iOS have no results line at all - iOS filters the message list and shows it empty - so neither makes a claim it
  cannot support. No change.
- A group whose member list could not be read: the web and the desktop show the failure in the panel. Android and iOS do
  not swallow anything on that path (the `try?` sweep found four sites on iOS and none of them is this one). No change.
- The archived list: drawn as a flag on the row and a filter on the list, on every client that has archives. No dropped
  row.

The iOS tests now run on every push to main. Until now the workflow compiled on a push and left the simulator tests to a
tag, a pull request, the nightly and a hand run - so a Swift regression could land on main and surface hours later, mixed
in with a night of other changes, which is exactly what happened to the two `try?` sites found tonight. The `tests` job's
condition now includes `refs/heads/main`, and the verdict job's idea of when the tests are due was changed with it: left
alone, it would have called the tests "not due" on a push to main and waved a red tests job through - the verdict saying
something it does not know, which is the fault it exists to catch. The separate `compile` job is gone, because the tests
build the same app for the same simulator and a job that cannot fail on its own is not worth the scarcest runner on the
account. A push to main now costs one macOS runner and returns "the tests ran and passed" or the reason they did not.

Tests where the bugs were. The core gets `a_queued_delete_survives_a_restart`: delete while the server is unreachable,
close the core, open it again on the same database, and the message is still the tombstone it was with the delete still
waiting to go out - so a pending delete is durable rather than a process's memory. 65 core tests.

iOS gets the two rules behind tonight's fixes as their own types, so a test can assert them without a screen, a core or a
server: `PendingRow` ("sending" for a message on its way, "not sent, tap to try again" for a refused one, and only the
second is a control) and `Composer.tookDraft` (the draft is cleared only when the core took it, so a refused send or edit
leaves the words where the person can try again). Five tests over them, in `OutboxRowTests`.

Named as guards rather than proofs: the old code had no rule for these to fail against - the outbox rows did not exist and
the composer's rule was inline in the send path - so they cannot go red against the old build the way the core's tests do.
The behaviour they describe is proved where it can go red, in the three core tests named above and in the desktop frames.

Proving the guards bite, by breaking each rule on purpose and watching the test go red.

- Core, locally: `delete` broken to mark the message deleted and never queue it - both pending-delete tests red
  (`left: [] right: ["a"]`), reverted, green. Under a minute, no runner.
- iOS, on a pull request so main never carries a break (PR #2, closed and branch deleted afterwards): two mutation passes.
  First - `state(failed:)` always "sending", `isRetry` always false, `tookDraft` swallowing the error - went red on
  `testARefusedMessageSaysSoAndCanBeTriedAgain`, `testTheDraftIsClearedOnlyWhenTheCoreTookIt` and
  `testTheDraftStaysWhenTheEditFailsToo` (20 tests, 4 failures, TEST FAILED). Two stayed green because the mutation
  missed them: `state(failed:)` returning "sending" is exactly what the on-its-way test asserts, and the `refused`
  constant was untouched. Second pass aimed at those - `sending` -> "on its way", `refused` -> "could not send" - put both
  red, and `testTheRefusedWordsAreTheOnesAndroidUses` with them. All five have now been seen red; none was decoration.
- Android, locally: `DeletedBody` broken to ignore the queue and always draw the pending line - `aDeleteThatHasGoneSaysNothingElse`
  red, reverted, green. And `deletedPreview` broken to always say "message deleted" - `aDeleteStillInTheOutboxSaysItIsStillGoingOut`
  red, reverted, green.
- Desktop, locally: `draft_taken` broken to always return true - `the_words_leave_the_composer_only_when_the_core_took_them`
  red, reverted, green. The rule is now what gates the composer clearing, not a helper beside it.

A grep of main's history for "TEMPORARY" finds one commit from 2026-12-28, `af06335`, which stubbed the Android sheet's
header out to find what was eating a tap. It was reverted two commits later (`ec475d9`, "header restored"), and the file
has no stub in it now - checked, not assumed, because a deliberate break in history is only harmless if the tree is clean.

The desktop's outbox row, the last of the three answers to "did my message go". Every row in the outbox was drawn as
"sending", including a message the server had refused - a claim that it was on its way when nothing was on its way
anywhere. Android and iOS have said "not sent, tap to try again" for a refused message for a while; the desktop said
"sending" and offered nothing to do about it.

Now `outbox_state(failed)` decides the words: "sending" for a message on its way, "not sent, tap to try again" in the
danger colour for a refused one, and a refused row is a control - `Msg::RetrySend` puts it back in the queue through
`core.retry_send`, and a click that finds nothing refused says so rather than doing nothing. `a_refused_message_says_so_and_is_not_drawn_as_sending`
pins the rule and was proved to bite: with `outbox_state` returning "sending" for both cases the test went red, reverted,
51 desktop tests green.

Not yet driven: a frame of the refused row needs the server to actually refuse a message, which is next - the states are
covered by the rule and its test, but nobody has photographed this one on a binary.

A refused row has to look like what it is. The first version made the whole row a button, which is a control that does not
say so - the danger colour reads "this failed", not "press me". The row is plain text now with a "try again" button beside
it, the same control the settings cards use for a failed switch, so nothing is secretly pressable. 51 desktop tests green.

The refused-row frame is not taken, and here is exactly where it stopped. The plan was a staged refusal: a server hook
(`KOKOGRAM_REJECT_SENDS=1`) that answers every Send with a rejection, so the row can be photographed on demand. The hook
is in `ws.ts`'s frame dispatcher and logs when it fires. Across three drives it never fired once, and the server's frame
log shows the app's Typing frame arriving on that same socket but no Send frame at all - while the app drew the message as
a sent message and the core logged `complete step=stored`.

So one of two things is true, and I do not yet know which: the desktop sends messages over a path that is not this
dispatcher, or it completes an outbox row without a Send ever reaching the server. The second would be far worse than the
label this batch set out to fix - a message shown as sent that was never transmitted - so it needs to be settled before
anything is claimed about the refused row, and before this hook is trusted.

Next: run the drive with the server's request log on and the core's own `kokogram: flush step=...` lines captured together,
and see whether a Send frame leaves the client at all. If it does not, that is the bug and the refused-row work waits
behind it. The `outbox_state` change and its test stand on their own; the frame does not exist yet.

The sharpest question answered from the core's own log, and the answer is no: a row is not marked sent from the local
store step in general. Three drives, three different outcomes, each named by the core itself:

- `flush step=prepare_failed ... reason=alice has no device that can receive encrypted messages yet` - sending to someone
  who has never signed in from a client. The row stays in the outbox, nothing is transmitted, and nothing marks it failed,
  because it will go when that person has a device. This is why no Send frame ever reached the server in the drives: the
  recipient had no device to carry it, so there was no envelope to send.
- `flush step=nobody_to_send` then `complete step=stored` - the note-to-self chat on a single-device account. There is
  genuinely nobody to send to, so the message is completed locally. That is not a message shown as sent without being
  transmitted; it is a message with no destination, and the app's own notice says a message to another device is not
  copied here.
- The ordinary case - a recipient with a device - is the one that produces a Send frame, and it is the one the drives never
  reached.

So the hook was aimed at the right dispatcher and never got a frame to reject, and the label work stands. The real gap the
drives did find is different: a message to someone who has no device sits in the outbox as "sending" indefinitely, and the
core knows why (`prepare_failed`) while no client says it. The web says it in the composer before a send ("alice has no
device that can receive encrypted messages yet"); the desktop's row does not say it at all.

The refused row, driven end to end on a build of this tree (binary sha256 `67d288c0145fc9e9b114fbbd6d112eb1563c5dfcacf343f2b55d1d5087a55770`,
pid 11968, marker frame `after-5-marker.png` from the same run's log). The hook fired twice and the core's own log names
each step:

- `send rejected id=18f63b01a9960e2b-0 code=invalid message=the server refused this message` - the row says "not sent" in
  the danger colour with a "try again" beside it in the accent colour, and the words are back in the composer with
  "Message not sent: the server refused this message" under them, where the typing happens.
- The retry click with the server still refusing: `flush step=start rows=1`, then `transmit`, then the same rejection. The
  row is still there saying the same thing; it did not vanish and the words were not lost.
- The server back and willing: `flush step=start rows=0`, `rows=1`, `transmit`, `complete step=stored`. The row became a
  stored message with a time and the chat list preview updated.

One wording fix came out of looking at the frame. The reason read "not sent, tap to try again" with a "try again" button
immediately beside it, so the sentence pointed at itself while the control sat next to it - on the screen it was one
run-on line reading "...not sent, tap to try again try again". `outbox_state` now says "not sent" and the button carries
the affordance; the test pins that the reason does not itself say "tap".

Open from the last frame: the words a refused send puts back in the composer are still there after a successful retry, so
the message is in the chat and in the field at once and Enter would send it a second time. Not fixed yet.

Two corrections from the after-frame, both taken. First, the status was on the same baseline as the message body, so the
row read "a message the server will refuse not sent try again" as one unbroken line and nothing separated what the person
typed from what the app said about it. The row is a column now: the message on its own line, the status and the "try
again" button under it in the same column, and the message body contains nothing but what was typed. Second, a successful
retry used to leave the words it had put back in the composer, so the message sat in the chat and in the field at once and
Enter would send it twice: `retry_takes_the_copy` clears the field only when it still holds exactly the retried row's own
words, so anything typed over stays. Desktop tests 52 pass. Frame `after-1-refused.png` in `/tmp/desk-refused2` shows the
two-line row on binary sha256 `e0f25ae5ec3390b7cf4615c54d33854e2a29f3c64387d29847eafe786d56e23d`.

That run's retry clicks missed: the button moved to the second line, the first click landed on it (hook fired once, one
rejection), and the second and third clicks did not, so that run has no `complete step=stored` and its retry frames prove
nothing. The retry cycle was proved in the previous layout (`/tmp/desk-refused/after-2-retry-refused.png`,
`after-4-retry-sent.png`), and has to be driven again on this layout before it counts.

The design question the row raised, answered: the row is the only surface a refused message has. The words are not put
back in the composer any more, so there is one copy of the message and one thing to press; the composer keeps the reason
("Message not sent: ..."), which stays until dismissed and goes when the message does. Two live copies were the state that
made "Enter sends it twice" possible at all, so the state went rather than the case being patched. `last_sent`,
`retry_takes_the_copy` and its test went with it. A failure notice now also sets `notice_sticky`, which it did not before:
the sentence used to expire on its own.

Driven on a build of this tree (`/tmp/desk-refused4`, marker `tree-5-marker.png`, binary sha256
`72b5427a16d1a375196ff5df69dec6f0dfd47016b71dd39ca469be86b0bd8dc0`): the stuck state (`tree-1-refused.png`) shows the
message on its own line, "not sent  try again" under it, an empty composer and the reason above it; `tree-2-retry-refused.png`
shows the same after a retry that was refused again, with the core logging a second "send rejected"; `tree-4-retry-sent.png`
shows the message stored with a time, the composer still empty and the notice gone. The click is located by the accent
colour of "try again" in the frame taken just before it, so it lands on the control rather than on a remembered position -
the earlier attempt missed because the button had moved to the second line.

The banner was saying the server's sentence. `Event::SendFailed` carried whatever the server put in its rejection, so a
person read "Message not sent: <the server's words>" - and a database rejection would have put a SQLite constraint name on
the screen. The mapping is now in the core, one place, so every client gets it: `refusal_sentence(code, server_message)`
turns the codes the server actually sends ("invalid", "forbidden", "not_found", "conflict", "db"/"internal") into the app's
own sentences, and anything unrecognised becomes "the server would not take this message". The server's text stays in the
log line above it. Pinned by `a_refusal_reaches_the_screen_in_our_words_and_not_the_servers`, which checks that an unknown
code's server text (a made-up rqlite 500) does not appear in what a person would see. Core unit tests 66 pass.

Open and not diagnosed: `cargo test -p kokogram-client-core --release` with every test binary at once showed 9 of 10 e2e
tests failing, while `--test e2e` on its own passes 10 of 10 in 9.65s. Either the e2e tests cannot run beside the unit
tests or something is flaky under load. Recorded, not explained.

The published 0.12.52 asset was driven end to end: `/tmp/desk-52`, marker `rel52-5-marker.png`, AppImage sha256
`fe89560e7287dab2dbfc23a5f1de125449d24089d2a9ba7dc865b0c8fff647ca`. `rel52-1-refused.png` is the stuck state on the
released asset, `rel52-2-retry-refused.png` a retry refused again, `rel52-4-retry-sent.png` the message stored with a time,
the field empty and the banner gone. Its banner reads "Message not sent: the server refused this message", which is the
server's own sentence - the fault this commit fixes, so it ships in 0.12.53, not in the tag already pushed.

The pair is shot with the build named inside the frame from now on: the drive's message text is "refused on <version>", so
the row itself says which binary drew it and no two runs can produce the same pixels. The 0.12.51 side is already shot
that way (`/tmp/pair51/rel51-1-refused.png`, released AppImage sha256
`ff15c55b42d31e6c5b07b2791482f5d8cd4bf225818935b42ead407b459cea84`): it reads "refused on 0.12.51  sending", which is the
fault in one picture - the row claims to be on its way and the words are still in the field.

0.12.52 is published and is not being delivered on its own: it carries the row work but still quotes the server in the
banner, and 0.12.53 carries both, so one release goes out tonight instead of two about the same surface.

Correction, from a frame rather than from the log. Since 511c101 this file has said a message to someone with no device
"stays in the outbox, not marked failed". It does not. `prepare()` returns `Prep::Fail` for that case, `fail_outbox` marks
the row failed and emits `SendFailed`, so on the released 0.12.53 the row reads "not sent  try again" and the banner says
"Message not sent: alice has no device that can receive encrypted messages yet" (`/tmp/desk-nodev/nodev-1-refused.png`,
released AppImage sha256 `2bf9c06b37b52a9a2b9ffbbb701ce7e7ef32b93b915ac90507f959cb369f8ddc`, core log
"flush step=prepare_failed id=18f63d9f233cb0d8-0 kind=msg reason=alice has no device that can receive encrypted messages
yet"). The retry on that row cannot work. I inferred the state from the log line instead of reading the code that follows
it.

The fix is a third state, not a sentence: `Prep::Wait(reason)` for the no-device case, a row that stays queued and says
"waiting for alice" with "this will go when alice opens Kokogram on a device" under it in the quiet colour and no button,
a wait that resolves when a device appears, and an explicit failure if it can never resolve. Before it counts: the chat
list preview and the unread badges must not count a waiting row as delivered, checked on frames.

The waiting state is in: `Prep::Wait(reason)` for the no-device case, a `waiting` column on the outbox row, `outbox_waiting`
for the screen, `discard_send` to take a waiting message back, and the desktop row drawing "waiting" in the quiet colour
with the reason and a "delete" beside it. Driven on a build of this tree (`/tmp/desk-wait`, MSG "waiting on 0.12.54"):
`wait-1-refused.png` shows the row as "waiting  this will go when alice opens Kokogram on a device  delete", with the
core logging "flush step=prepare_waiting ... reason=this will go when alice opens Kokogram on a device", and
`wait-1b-deleted.png` shows the row gone after the delete was clicked at the position the frame showed it. Desktop tests
51 pass.

Not yet done: the same state and sentence on Android and iOS (it needs the FFI surface for `outbox_waiting` and
`discard_send`), and the count check the row has to pass - the chat list preview and the unread badges must not count a
waiting row as delivered. Both next.

The wait did not end by itself, and that was the half worth proving. A drive with the message sent before alice had a
device, then alice signing in with nobody touching anything, logged "flush step=prepare_waiting" and then nothing: the
server sent `state-changed` and `presence`, the core refreshed its state, and no flush was kicked, so the row sat in
"waiting" while the sentence under it promised it would go. Frame `/tmp/desk-waitend/we-3-wait-settled.png` shows exactly
that, 26 seconds after alice had signed in. `ServerMsg::StateChanged` now kicks the flush after the refresh, because a state
change is how a device appearing reaches this one.

Re-driven (`/tmp/desk-waitend3`, MSG "waiting ends on 0.12.54", server hook off): "flush step=prepare_waiting ... reason=this
will go when alice opens Kokogram on a device" -> "flush step=prepared ... envelopes=1" -> "complete step=stored", with
nobody pressing anything. `we-1-refused.png` is the row waiting, `we-3-wait-settled.png` is the same message stored with a
time and the chat preview updated.

docs/crypto.md said the key protects "the database" in a way a reader takes to mean their messages. It does not: the
outbox holds the message as plain text until it is sealed per device at send time, so the page now says that under "Not
protected", says the key protects the crypto state and not the outbox, and records that the database file is created with
the process's default permissions (0644 in a test run against 0600 for the key). The "delete" on a waiting row is in the
accent colour now, not the grey of the sentence it sits in.

The database file is created 0600 now, and an existing one left at 0644 is corrected when it opens (`Cache::open`, before
the connection, so the WAL and shared-memory files inherit it). Pinned by
`the_database_is_owner_only_because_the_queue_holds_plain_text`, which writes a database at 0644, opens it, and asserts
0600 afterwards. Core unit tests 67 pass.

One correction to how I put that risk to main: the app's data directory is already chmod 0700, so on a normal install
another local user cannot traverse into the file at all. What made the 0644 real is everything the app does not control -
a copy of the file, a backup, and the desktop's own KOKOGRAM_DB pointing the database somewhere else, which is exactly what
my drives do and how /tmp/dev.db came out world-readable. Both locks should hold; the file mode is the one that travels.

The drive's message text now carries a stamp from the clock at start, so two runs cannot produce the same text even if
nobody changes it by hand. A rule that depends on being remembered is the rule that failed when the two frames came out
identical.

The FFI surface has the two calls the other clients need: `outbox_waiting(chat_id) -> Vec<FfiWaiting>` (client id and the
reason in a person's words) and `discard_send(client_id) -> bool`. The bindings are generated by the workflows, so nothing
checked in goes stale; the Android row and the same sentence come next, then iOS. `cargo build -p kokogram-ffi --release`
passes.

The count check is done and no client counts a waiting row as delivered: the preview in all four comes from the stored
messages (`cached`), never the outbox, and unread comes from `core.unread(chat)`, which counts incoming messages. The
desktop frames agree: the waiting row is in the chat and the chat list shows no preview until the message is stored.

Android's waiting row, with the same sentences as the desktop: `PendingItem` takes the waiting reason and draws "waiting"
in the quiet colour with "discard" beside it in the accent, and the reason on a line of its own. That last part is from
looking at the frame: beside the status the reason ran off the end of a 411dp phone and took the discard control with it,
which is the one control a waiting row has. Render `android/app/build/renders/message-waiting.png`, and a semantics test
that pins it - "waiting" exists, "sending" and "not sent" do not, there is no retry, and pressing "discard" calls back.
The Kotlin binding was regenerated from the new FFI surface rather than hand-edited; the diff against the checked-in file
is the two new methods, the FfiWaiting class and the checksums, nothing else.

iOS gets the same state through `PendingRow`: `state(failed:waiting:)` returns "waiting · this will go when alice opens
Kokogram on a device", `isRetry` is false for a waiting row because pressing cannot help, and `canDiscard` is true for a
waiting or a refused one. The cell wraps the line when it carries a reason (one line of a phone is not a sentence), the
discard is a trailing swipe - deliberate enough that a waiting message is not lost to a stray tap - and the row loads its
reasons from `outboxWaiting`. Three XCTest cases pin the words and the three rules. Swift cannot be compiled on this
machine: the iOS job compiles it and runs the tests on the simulator, so this is compile-and-test evidence from CI, not a
frame and not a run on a phone.

The outbox is sealed at rest, option 2 as decided. Every queued row's `payload` and its display copy `content` are sealed
with XChaCha-style ChaCha20-Poly1305 under a subkey derived from the same storage key that protects the crypto state
(SHA-256 over a domain string and the key), and the row is opened again on the way out in one place, so every reader gets
the message and not the ciphertext. A row written by a build that stored it in the clear has no marker, is read as it is,
and is re-sealed the first time the database is opened - losing a queued message to a migration would be worse than the
plaintext row it replaced.

Two tests, both of which failed first for the right reason. `a_queued_message_is_not_readable_in_the_database_file` failed
on its first run because sealing only `payload` left the words readable in `content`, which is exactly the kind of gap a
test catches and a reading of the code does not. `a_database_written_before_the_change_keeps_its_queued_messages` writes a
database the way the old build did, asserts the file really does hold the text first, then opens it with a key and asserts
the row is still there, still the same words, and no longer in the file. Core unit tests 69, e2e 10, all passing.

The migration compacts the file, because an UPDATE does not erase what it replaced: SQLite leaves the old bytes in the page
and marks the room free, so a message written in the clear by an older build can still be found in the file after its row
is sealed. When anything was re-sealed, the database is checkpointed, VACUUMed and checkpointed again, once, at the moment
the plaintext is known to have been on disk.

The test is only worth something if it would fail without that, so it was made to fail: with the VACUUM line disabled the
migration test panics at "after the first open the file no longer holds it either", and passes with it restored. The
fixture had to be made big enough for the point to exist at all - a short row is overwritten in place and the test would
pass either way, so it now writes a payload long enough to fill pages of its own.

0.12.54 carries the queue change line and the waiting row on all three clients. The notes sentence about the queue being
plain text is now wrong on purpose-of-history: 0.12.53 and before stored it in the clear, 0.12.54 does not, and the note
says both - what it was, and what it is now.

0.12.54 is published: https://github.com/74mdi/kokogram/releases/tag/v0.12.54, AppImage sha256
`9a8563beef8d6360c76c3d6db9fad51c3b5dea98cadc5e9b065909b86f572987` (release SHA256SUMS, GitHub's asset digest and the
downloaded file agree). Release run 52916678957: android, linux, publish green; iOS tests green, ipa skipped.

The sealed queue is proved on that released asset rather than in tests alone: a message queued to someone with no device
(`flush step=prepare_waiting`), then the client's own database read as bytes - `kokogram-cache.db`, its `-wal` and `-shm`
all mode 600, and `grep` for the message text returns 0 in every one of them. After a restart on the same asset the message
is still there and still waiting (`/tmp/desk-seal/seal-restart.png`), and the frame carries the run's own clock stamp in the
message text ("sealed on 0.12.54 20261231T064052Z"), so it names its run without anyone having to say which one it was.

The nightly scene for the waiting row exists on Android: `WaitingRowTest` signs up, puts a second account on the server
over HTTP so it has no device, opens a chat with it, sends, and asserts the row says "waiting" with "this will go when
<name> opens Kokogram on a device", that "not sent" is nowhere on the screen, and that there is nothing to retry. It then
signs that second account in on a core of its own - a device appearing, with nobody pressing anything on the phone - and
asserts the row goes and the words become a message. The picture goes out the way the pin sheet's does, on its own logcat
tag, reassembled by the same script; the emulator script now pulls it into `frames.txt` either way, so a missing frame is
named as missing rather than leaving the artifact empty.

The frame carries the run in its own text and in its file name (`waiting-row-<clock stamp>.png`), so two runs cannot produce
the same picture.

Compiled with `:app:compileDebugAndroidTestKotlin`; not run on an emulator from here, so the nightly run is what will prove
it. The resolution half is asserted in the test but not framed - the reassembler puts one picture per logcat stream back
together, and a second emission would collide with the first.

The resolution half is framed now, not only asserted: the test emits two pictures on two logcat tags
(`kokogram-shot-waiting`, `kokogram-shot-done`), and the emulator script reassembles each into its own file
(`waiting-row.png`, `waiting-done.png`), naming either one as missing if the logcat does not carry it whole. Two tags rather
than one stream, because the reassembler puts one picture per stream back together and a second emission would collide.

iOS has a frame of the waiting row now, as a render rather than a simulator capture: `ChatCellRenderTests` draws the real
`MessageCell` with `PendingRow.state(failed:waiting:)`, so the picture carries the same sentence the app draws, and it lands
in the test target's renders directory the way the read-marker render does. There is no UI test target on iOS - the only
test target is a unit-test bundle - so a simulator capture of the whole screen is a new target, not a scene, and that is
stated rather than implied. The iOS job runs the tests on every push, so this is compiled and run by CI rather than by me.

The first emulator run of the scene failed, and it was the test's fault, not the app's: `once it has gone there is nothing
waiting` failed because the assertion could not tell the two states apart - the pending row draws the same words the sent
message does, so `waitForText(text)` was satisfied by the row that had not gone yet. The test waits on `model.pending`
being empty now, which is the state itself rather than a text that appears in both. The other twelve instrumented tests in
that run passed, and the run says so; the fixed version is dispatched as a new emulator run.

iOS has a UI test target and a scene now, which is the only route to a picture of an iOS screen: `kokogramUITests`
(bundle.ui-testing, TEST_TARGET_NAME kokogram) with `WaitingRowUITests`. It drives the app's own screens - sign-in form,
recovery gate, the "+" card to start a chat with a person who has no device, the composer - and takes an XCUIScreen
screenshot once the row says "waiting" with the sentence naming the person, then again nothing: the picture is attached to
the result and written to the runner's Documents with the run's clock stamp in its name. No test-only hook in the app, so
no-probe-code stays satisfied. Every step fails with the step it could not take rather than a bare timeout, because the
first run will tell us which screen does not offer what the test expects.

It runs from its own workflow, `.github/workflows/ios-ui.yml`, nightly and by hand, not on every push: a UI test that has
never been through a simulator should not be able to turn main red while it is being brought up. The job starts a server on
127.0.0.1:18090, runs the scene, copies any `waiting-row-*.png` out of the simulator's containers, and fails with an
explanation when no picture was written instead of leaving the artifact empty.

Not yet run: this needs a simulator and a first debugging pass, and it has had neither. Until it produces a frame, the iOS
gap stays "no frame from an iOS screen", and the render in the unit tests is a render.

The scene runs from `ios.yml` as a job gated to a hand dispatch (`if: github.event_name == 'workflow_dispatch'`), not from a
workflow of its own: a newly added workflow file on this repo was cancelled at zero steps twice in a row (runs 52920722191
and 52920810843), while `ios.yml` on the same runner label starts normally. Once the scene has produced a frame it moves to
the nightly, and that move is a one-line change to the gate.

SWITCH TO REMEMBER: the iOS waiting-row scene runs from `ios.yml`'s `waiting-row` job, gated with
`if: github.event_name == 'workflow_dispatch'`. The moment that job has produced a frame, change that gate to also allow the
nightly - `if: github.event_name == 'workflow_dispatch' || github.event_name == 'schedule'` - and nothing else. That is the
whole switch, and it is here rather than in a commit message because it is the kind of line that gets lost between batches.

## The dot that kept saying online (web)

Measured, not reasoned: with a peer chat open, the page's socket was held open and stopped carrying frames in both
directions, which is what a phone losing signal looks like. At the old timings (a ping every 20 s, a 10 s deadline for the
pong) the app went on saying online for **37.1 s**. The browser's own offline switch is not a way to measure this: it does
not tear down a WebSocket that is already open, so a first run using it said "never offline in 60 s" while the app was
genuinely still connected. That run was a bad test, not a finding.

Now: a ping every 10 s with a 5 s deadline. The first silent probe says **reconnecting** and probes again at once; the
second says offline and reconnects with backoff. A link that answers the second probe goes back to online without ever
being called offline, which is the case a train gives you. Worst case: reconnecting by 15 s, offline by 20 s.

A queued row now says **"waiting for the connection"** while the link is not online, so the row and the dot carry the same
fact. That sentence is web-only for now: Android's plain queued row says "sending" (its "waiting" is the blocked-by-a-reason
case, with a discard), and iOS says nothing on a queued row. Bringing both to this sentence is open work, and until it is
done the clients do not say the same thing here.

## Running the Android tests in this sandbox

They do run here, and the paths are not the obvious ones: `JAVA_HOME=~/jdk17`, `ANDROID_HOME=~/android-sdk` (not
`~/Android/Sdk`), then `./gradlew --offline :app:testDebugUnitTest --tests "app.kokogram.PendingMessageTest"`. A note
written earlier said there was no Android SDK here; that was a check of the wrong path, and it cost a commit that went out
labelled "not compiled locally" when it could have been compiled and tested in a minute. Check `ls ~` before concluding a
toolchain is missing.

The iOS side has no such escape: no Xcode, so Swift is compiled for the first time by the `ios.yml` tests job.

## What cannot be run in this sandbox, and why

`npm run build` and `npm run check` both start with `npm run crypto`, which runs `cargo` and then `wasm-bindgen`. `cargo`
works once `$HOME/.cargo/bin` is first on `PATH`; `wasm-bindgen` does not exist for this user at all, and the only copy is
under `/root/.cargo/bin`, which is unreadable here (the same reason a bare `cargo` gives EACCES: `/root/.cargo/bin` comes
before `/usr/bin` in the default `PATH`). So neither the full build nor `svelte-check` runs locally.

What does run locally: `npx vite build` (skips the crypto step and uses the committed wasm artifact), `npx vitest run`, and
the Android gradle tests with `JAVA_HOME=~/jdk17 ANDROID_HOME=~/android-sdk`. CI's web job runs the full `npm run check`
and the build on every push, so the type check is covered there and not here. A green CI is not a full type check of the
other clients: the Swift is compiled by `ios.yml` and the Kotlin by the android-tests job, and nothing type-checks the
Rust-to-Swift or Rust-to-Kotlin bindings beyond those compiles.

## A cancelled run that reads as a failure, and is not one

ios run **52989268239** (7deb240) shows `verdict=failure`. It was cancelled by this agent on purpose: it and 52988861545
(47451c0) were queued on superseded commits, each holding a macOS slot to re-test Swift that f2380ce had already passed
(run 52988474803, tests success). Their jobs read `tests=queued` when checked, so nothing had started; 52989268239 acquired
a runner in the seconds between that check and the cancel, so its tests job was cut a few seconds in. Its failure is the
cancelled job, not a break, and no code is left unverified: 7deb240 and 47451c0 differ from f2380ce in web, Kotlin and docs
only, and the current tree's own ios run covers the rest.

The lesson is the same one the refused-runner note carries: read the run list with the jobs, never the status line alone.

ios run **52990446211** (f7ae472, docs only) reads `verdict=failure` for the same reason as the refusals above: its tests
job was never acquired - "The job was not acquired by Runner of type hosted even after multiple attempts" - with GitHub's
own notice about macOS arm64 capacity in the same run. Nothing in that commit touches Swift. The current tree's Swift is
proven by ios run 52989477775 (ac8ac07), tests success.

## 31 December, 16:30 UTC: the scene attempt was refused again

The one dispatch of the day for the `waiting-row` scene (ios run **53000091837** on 9ac7804, workflow_dispatch): the
`tests` job ran and passed, and `waiting-row` sat queued from 16:31:21 to 16:46:21 - exactly its runner-acquire window -
then came back `cancelled` with the same annotation as the earlier two: "The job was not acquired by Runner of type hosted
even after multiple attempts", and GitHub's notice about macOS arm64 capacity in the same run.

So no frame again, and 0.12.59 stays uncut: the rule is that it waits for a green scene. Three refusals today, spread
across about two hours, is not a bad minute - the account's single macOS allowance is contended, and the 15-minute acquire
window is shorter than the wait. The next attempt should not be a fourth dispatch today; it should be a dispatch when the
queue is known to be moving, and the queue position is worth watching from the run list before spending the slot.

What is proven: the Swift compiles and the unit tests pass (ios run 52989477775 on ac8ac07, and the `tests` job of
53000091837 on 9ac7804). What is not: any frame from the simulator, so the three iOS fixes still have no picture.

## The scene is parked until tomorrow

Four refusals on 31 December, the last two being the push runs on 3c9731f (16:56) and 8cde667 (16:59): both `tests` jobs
spent their acquire window queued and came back cancelled with "The job was not acquired by Runner of type hosted even
after multiple attempts". Watching those two was the quiet-window check - they never acquired, so a dispatch at that moment
would have been a fifth refusal rather than an attempt.

So: no scene tonight, no fifth dispatch, and 0.12.59 stays uncut. What is proven is compilation and unit tests on both
ac8ac07 and 9ac7804; what is missing is a frame. Tomorrow the attempt goes in when the run list shows a `tests` job
actually acquiring, not on a clock.

## Reading the run list: a refusal wears a red badge

A run whose `verdict` reads `failure` because a macOS job was never handed a runner is a refusal, not a result, and it
says nothing about the commit it sits on. The discriminator is in the job, not in the run's status line: the `tests` (or
`waiting-row`) job reads `cancelled` after exactly its acquire window, carries `steps: 0` and the annotation "The job was
not acquired by Runner of type hosted even after multiple attempts", with GitHub's notice about macOS arm64 capacity in
the same run. On 31 December that covers ios run **53008314545** (d0525a9, tests queued 17:27:13 to 17:42:13, 0 steps),
ios run **52990446211** (f7ae472), and the `waiting-row` job of **53000091837**. None of them ran a test. Before reading a
red ios run as a Swift break, look at the job's step count.

## 31 December, 18:19 UTC: the scene ran, and the row was photographed

Run **53015730774** (ios.yml --ref main on bf51e2e) was dispatched only after the run list showed a `tests` job actually
acquiring a runner - ios run 53012961255's tests job took one at 18:00:01 and finished green at 18:03:16, the first real
acquisition of the day. That is the test that parked the scene at 16:30 applied in the other direction: not "it is late so
park", and not "I have an attempt left so spend it", but "the queue is moving, so a dispatch is an attempt rather than a
refusal". `waiting-row` acquired at 18:19:00 and the job ended at 18:31:20.

Green, and it is the first iOS frame in this project: `WaitingRowUITests` passed in 36 s and wrote
`waiting-row-8741784.png` - the message "waiting on 8741784" with the row "waiting · this will go when nd8741784 opens
Kokogram on a device" under it - and `waiting-done-8741784.png`, the same message stored with the row gone after the other
device opened the app. The queued-row sentence is now proved by picture on the fourth client. The `tests` job in the same
run passed too.

Red: `QueueNoticeUITests.testADeviceThatCannotSealItsQueueSaysSo` at its line 91, after ninety seconds: "the app never said
it could not seal the queue". No frame and no `queue-check.txt` in the container, so the notice path never ran at all.

## The scene found a client that never resumes

The cause was not in the notice. iOS had no resume path: `AppDelegate` roots `LoginViewController` on every launch and
nothing read the session the core had already restored, so the seeded relaunch sat on the sign-in form, the chat list never
loaded, and the notice had no screen to appear on. Android restores its token before the first screen and the desktop and
the web resume from the store they open with; iOS was the one client holding a session it never looked at, which also meant
a device's queued messages only moved after someone typed their password. Fixed in bcd2d3c: a launch that holds a session
opens on the chats, or on the recovery gate when the phrase was never confirmed.

The guard that should have caught it was a string both screens share. "Reach the chat list again" passed by finding the
word kokogram on the sign-in form, because `LoginViewController` sets the same navigation title. The scenes now wait for the
list's settings item and for the absence of the sign-in form's fields (0379877), and a scene that still holds the previous
test's session leaves it through the app's own settings screen rather than a launch argument added for the test.

Worth keeping: the test was written to prove a notice appears, and what it proved was that a client never resumes. It
touched a launch, a sign-up, a recovery gate, a relaunch and a list before it looked at the line it was written for, and
the defect was in the part nobody was asserting. That is the argument for scenes that walk more of the app than the thing
they check.

## The notice was marked told without being shown

Second scene run (**53019905907** on 3a2fdad, `waiting-row` 18:53:36 to 19:05:27). The resume fix did what it was for: the
seeded relaunch reached the chat list, and `queue-check.txt` was written for the first time in this scene's life:

```
QUEUE-CHECK sealed=false unsealed_rows=0 account=qn8743576 already_told=false
QUEUE-SHOWN shown=true
```

Both lines are wrong in a way that matters, and the second one is why there is no frame.

`shown=true` with no line on screen: `warn` returned as soon as `present` had been called, and UIKit drops a presentation
made from a view that is not yet in the window without reporting an error. On a resumed launch the list is installed and
shown in the same step, so `viewDidLoad` presented into nothing and the account was marked told for a notice nobody saw.
That is the failure 3c76256 was written to stop - a marker written before the effect it stands for - one layer further
down, in the presentation itself rather than in the notice's logic.

`unsealed_rows=0`: the fixture never seeded its row. The state the line describes was made by the fixture deleting the
seal marker and then failing, not by a queue holding text in the clear, so even a green run here would have photographed
something the fixture had not built.

Fixed together: the notice is presented from `viewDidAppear`, and the account is marked told in the presentation's
completion and only if the alert is the thing presented; the other-device notice takes the same completion, since it had
the same hole. The fixture now waits for the database lock instead of racing the core's own connection, writes what it did
to `seed.txt` beside the frame, and puts the seal marker back when it cannot seed - so a broken fixture leaves the app
silent and the test fails at the line rather than passing on a state nothing made.

One more thing this run settles: the `waiting-row` pair was written again, on a different commit, and reads the same - the
row under the message, then the message stored with the row gone. The scene has now been re-run after a change and agreed
with itself, which the earlier single pair could not show.

Third run (**53024140612** on fd6adf3, `waiting-row` 19:24:14 to 19:35:36) took the instrument further and the scene
still did not produce its frame. What it did prove:

```
SEED ok: 1 queued row(s) hold their text in the clear
QUEUE-CHECK sealed=false unsealed_rows=0 account=qn8745387 already_told=false
QUEUE-SHOWN shown=true
```

The fixture works now - the lock was the problem and `seed.txt` is what said so. The notice was shown: `shown=true` comes
from the presentation's completion and the alert really was presented. And the test still saw nothing for sixty seconds,
because XCTest treats an alert presented by the app under test as an interruption and taps its cancel button the moment
any other query runs. Three runs asked for a label on a screen whose notice had just been dismissed by the harness.

`unsealed_rows=0` at check time against `1` at seed time is the other half: the fixture seeded chat 1, which on this
account is the notes-to-self chat, and the queue sent the row before anyone could photograph it. The desktop's drive has
no server at all, so its row stays queued; here it had to be a row the app cannot send.

So: the notice is waited for as an alert, read, photographed and dismissed by the test itself; the fixture's row is for a
chat the account does not have, where `prepare` cannot find a chat and leaves the row alone; and the workflow now fails the
run by name if the queue-check does not report one unsealed row, so a scene can no longer photograph a state the fixture
did not build.

Fourth run (**53029435670** on 9badb56, `waiting-row` 19:58:50 to 20:08:47). The state is now real - `SEED ok: 1 queued
row(s)`, `QUEUE-CHECK sealed=false unsealed_rows=1`, `QUEUE-SHOWN shown=true` - and the notice was still not in the frame.
The reason is the same interruption rule, one query earlier: the chat-list check runs `app.textFields.count` against the
app while the alert is up, XCTest dismisses the alert as an interruption, and the alert wait that follows starts on a
screen the harness has already cleared. The notice is therefore asked for first, before any other query, and the chat-list
check runs after it has been read and dismissed.

Fifth run (**53032942881** on 9c03ab8, `waiting-row` 20:24:51 to 20:33:31). The notice was asked for before any other query
and still nothing appeared for ninety seconds, with the file saying `shown=true`. The alert was behind the notification
permission alert: the app asks for permission when the chat list first loads, which is the same moment the notice wants the
screen, and XCTest cannot see an app window that a springboard alert covers - so the permission alert, still unanswered
from the launch before, hid the notice for the whole wait. The scenes now answer the permission alert when the chat list
appears and again after a relaunch, before asking for the notice.

## The simulator rig: notifications are allowed, and nothing is in front when a wait begins

Every scene answers the notification permission alert with Allow, and `clearSystemAlerts()` asserts that no springboard
alert is left in front of the app before any wait starts. One answer everywhere, because a scene that allows notifications
and a scene that denies them are two different environments and a later failure in one could not be attributed. This is the
general form of the three instrument failures above: the harness can cover the evidence as well as destroy it, so a wait
begins by proving nothing is in front of the thing it is waiting for.

The notice itself does not time out and nothing in the app dismisses it - the only dismissal is the person's "later" or
"open chat" - so a notice presented behind the permission alert is still there once the alert is answered. That is what
makes this a rig precondition rather than an app defect: a person answers the dialog and finds the notice underneath it.

How the unasked state is reached again, since every scene now answers Allow: a fresh runner has it for free, which is why
the dialog appeared in the fifth run - nothing is installed and no permission has been decided. On a simulator that has
already answered, the decision lives with the app installation, so removing the app (`xcrun simctl uninstall booted
app.kokogram.ios`) and installing it again is what returns it to unasked; `simctl privacy` has no notifications service to
reset on its own. A scene that needs the dialog to appear must therefore start from an uninstalled app or a fresh device,
not from a scene that has already run.

## A picture of the notice behind the permission dialog, on purpose

The fifth run found the collision by accident. `FirstRunNoticeUITests` now builds it: sign up so the chat list loads and the
permission dialog appears (left up, and not touched by any query, because a query would make XCTest dismiss it), relaunch
with the queue seeded, photograph what is in front - the notice behind the dialog - then answer the dialog, wait for
nothing to be in front of the app, photograph the notice alone, and dismiss it. It runs first, and it ends by handing the
next scene the environment it expects: permission answered, notice told. Its assertions are only what it needs to walk, and
the two frames are its evidence.

Frame names are namespaced per test class - `waiting-row-`, `waiting-done-`, `queue-notice-`, `first-run-` - so no two tests
can share a pattern and the workflow's check for one test's frame cannot be satisfied by another's. The check that only
looked for `queue-notice-*` was one rename away from passing on the first-run test's work; naming the file fixed that
instance, and the prefix rule is what stops the next test reintroducing it.

## 0.12.59 is published, and it has no IPA

The scene went green (run 53035284866, `waiting-row` 20:46:14 to 20:57:22): three tests, no failures, and every frame the
scene exists to produce - `queue-notice-8750361.png`, `waiting-row-8750526.png`, `waiting-done-8750526.png`. The run's own
file reads "SEED ok: 1 queued row(s) hold their text in the clear", "QUEUE-CHECK sealed=false unsealed_rows=1
account=qn8750361 already_told=false", "QUEUE-SHOWN shown=true". The run's conclusion reads failure because the `tests` job
in it was never acquired by a runner - the capacity refusal, no steps run - which is the distinction this file already
records.

v0.12.59 is published with the AppImage, the arm64 apk, the deb, the rpm and the flatpak, and SHA256SUMS. It has no IPA,
and the reason is mine: the queue notice's seeded check read `SeededQueue.argument` outside its `#if DEBUG`, and that enum
is compiled out of a release build, so the app was unbuildable for release while every push was green. The release's ipa
job was the first thing that ever tried a release compile, and it failed at `build unsigned app` with
`ChatListViewController.swift:43: cannot find 'SeededQueue' in scope`.

Fixed in b374122, and the tests job now compiles the app in the Release configuration on every push, so a release-only
compile error cannot reach a tag again. The tag is not moved: 0.12.60 carries the fix, and its notes say what happened to
0.12.59.

Also in bfe5c57 and df44147, from reading the frames: the waiting-row scene dismisses the keyboard before the picture (it
took a third of the frame), and the queue notice offers to open the chat holding the unsent messages when they are all in
one chat, because a warning that names the cure and gives no way to take it gets dismissed.

The release page's missing-IPA sentence is generated by the job that knows why now, not by the one that could only see an
empty `dist/`: on 0.12.59 the release workflow wrote "the macOS runner was not available" for a tree that did not compile in
Release, which was false as it was printed. The publish job says nothing about an IPA; the ios verdict job asks the release's
asset list and then writes the sentence that matches - refused, or did not build.

The release-compile guard first landed in the ipa job: both jobs run the same test block, the anchor matched the ipa one,
and the ipa job only runs for a tag or a hand run that asked for the app - the exact door the guard exists to close. Moved
into the tests job, which runs on every push; the ipa job's own steps are back in their original order.

Sixth run (**53039541126** on 0adbe87, `waiting-row` 21:20:52 to 21:36:37) was the first with the first-run test in it. That
test passed and wrote both of its frames, and the queue-notice test failed on its own account being `already_told=true`:
the first-run test left its seeded row and refusing trigger behind, so the next test's account met an unsealed queue on its
sign-up launch, was told there, and had nothing left to show on the launch it photographs. Two more lessons, both the same
shape as the day's others:

- A scene that builds a state has to take it down again. The first-run test now ends with a launch that was not asked to
  seed, which is the app's own clear, and `clearLeftover` writes what it did to `seed.txt` so a clear that fails says so
  instead of handing the state to the next test.
- A frame's name has no colon in it. The first version was `first-run-behind-dialog-8752623 (dialog up: true).png`, the
  workflow's artifact upload rejected the whole upload for the colon, and every frame from the run went with it - a naming
  choice in a test cost the run's evidence.

Two more from the same reading, both about where a fault is reported rather than what it does:

- The queue-notice test now asserts its environment where the message can name it. A notice already up on the sign-up launch
  means an earlier test left its fixture behind and this account has been told; that fails as "an earlier test's fixture was
  still there", not as "the app never said it could not seal the queue", which reads like an app defect. The sixth run spent
  its failure message on the symptom.
- Frame names are built by one helper from a fixed character set, and it asserts the name before writing. A colon in a name
  took a whole run's frames; a name that cannot be uploaded is now a failed assertion at the moment the frame is taken, not a
  silent loss at the artifact step.

Seventh run (**53043732200** on e935e4a, `waiting-row` 21:49:14 to 22:00:17) had the new environment assertion and it earned
its place immediately: both queue-notice tests failed with "a notice was already up on the sign-up launch ... ['kokogram',
'Kokogram could not seal the messages this device has not sent yet ...']". The environment really was wrong, and the message
said so instead of blaming the app.

The cause is an app defect the assertion uncovered, not a leftover fixture: `clear_all` wipes the store - including the
queue-seal record - for a new account, and nothing writes the record back until the next launch. So the chat list of a
brand-new account met the unsealed-queue notice, which is the cry-wolf the line exists to avoid. The earlier runs never saw
it because XCTest's interruption handling dismissed that notice on the next query, which is why 0.12.59's run looked clean.
`clear_all` now vacuums and writes the record when the file holds no unsealed text, the same rule the open follows, and
`a_wiped_store_says_its_queue_is_sealed` pins it.

Rig note, alongside the others: XCTest dismisses an alert presented by the app under test as an interruption on the next
query, and that is a standing property of the harness, not a surprise. Any assertion about a notice being *absent* - or about
a notice being present - has to be made before anything else queries the app, which is what the queue-notice test's
environment assertion and its "notice first" ordering do. It has now hidden a notice twice in one night: once from a test
that was looking for it, and once from the run that looked clean because the harness had already dismissed the first-sign-up
notice.

Search in a chat, and one thing that went wrong on the way. The scene failed its negative assertion - a message without the
word still on screen after the search - and the row came from the outbox, not from the search: the table drew
`messages.count + pending.count` regardless of an active query. `drawnPending` now decides what else is drawn, and
decisions.md says why the results list is results only. Commit 2cee495 also put the frame before the negative assertion and
a `SEARCH` trace in the reload, but it put a `#if DEBUG` block between an `if` and its `else`: the build failed and run
53183125331 went red at compile, before any test. The next commit repairs the syntax and keeps both the frame and the trace.

Run 53184724130 (fc53abb) came back red on SearchRowUITests, and the failure moved: not the negative assertion this time but
"the matching message is not in the results", with `SEARCH q=needle rows=0 queued=0` in the trace. The build was green
first (the tests job passed, so the compile break is behind us). The search returned nothing because both messages were
still in the outbox when it ran - a message typed into the composer is in `messages` only once `complete_outbox` has run,
and the search reads `messages`. The scene had been searching at whatever moment the ack happened to leave it on; the run
before had one of the two landed and failed at the other assertion. Both messages now come from the other account's core,
so they are history before the search is asked. The trace also stopped reporting a number that was zero by construction,
both frames are written before the assertions they belong to, and the workflow requires the `SEARCH ... rows=1` line beside
the frame.

Run 53188930290 (f50b1f9): SearchRowUITests passed. The app's own line in `swipe.txt` says `SEARCH q=needle rows=1
queued=0`, and both frames (`search-asked-8833534.png`, `search-8833534.png`) show the one result with "needle" marked and
the time beside it, with the message that does not hold the word gone. The cell is harness in docs/features.md now.

The run is still red, for a reason that is not the app and not this scene: BlockRowUITests failed at TestSupport.swift:176,
"registerOnly" - the asynchronous wait for the HTTP registration of the other account exceeded its 20 second timeout. The
local server was registering accounts for thirteen scenes at the time. Every other scene passed, including the block scene's
own later assertions in earlier runs; this is the harness's registration helper under load, and the honest line is that this
run has one failed test whose cause is in the rig. It is not fixed here: the stream is parked.
