# Decisions

Why things are the way they are. Newest first.

## D9 (2026-11-30) - a recovery phrase that restores access, not history

Decided with the recovery slice. The user asked for a phrase shown after sign-up, usable to get back into the
account, and visible in settings.

- **What it is.** 12 words from the BIP-39 English list: 128 random bits and a 4 bit checksum. The checksum catches a
  mistyped or swapped word on the device, before anything is sent. Every client makes it with the same Rust code
  (`kokogram-crypto`, `recovery.rs`, checked against the BIP-39 test vectors), the web client through WASM.
- **The server never sees the phrase.** The device sends a verifier: SHA-256 of the canonical phrase under a fixed
  label. The server keeps an Argon2id hash of that verifier, the same way it keeps the password hash. A stolen
  database gives nothing that works as a phrase, and 128 bits cannot be guessed. Recovery is rate limited like login.
- **So the server cannot show it.** Settings reads the phrase from the device that made it: it sits next to the
  session token in the device's local store and is removed on sign-out. A device that signed in with only a password
  does not hold it. There settings offers "make a new phrase": it asks for the password, replaces the verifier on the
  server and the old phrase stops working. The other design, keeping the phrase on the server to show it anywhere,
  would let anyone with the database or a server admin take over every account, so it was rejected.
- **Accounts from before this change** have no verifier. They set one the same way, from settings, with the password.
- **What recovery does.** `POST /api/recover` with the username, verifier and a new password sets the password,
  signs every other device out, closes their open sockets and returns a session for the new device. Whoever holds
  the phrase therefore wins over whoever holds the password. That is the point of a recovery path, and it is why the
  phrase has to be as private as the password.
- **E2EE is not touched.** The phrase recovers access to the account on the server. It carries no message key. Keys
  are per device and are never backed up, so recovery signs in a new device with new keys. Contacts see a changed
  safety number and are warned. History that lived only on a lost device is gone. This is stated on the sign-up page
  and in settings. A phrase that also restored history would need an encrypted key backup, which is a different and
  larger feature.
- **A server that is compromised** can still reset a password by itself, as before, but it still cannot read
  messages or pass as the user to a contact without the safety number changing.
- **Not done:** no change-password screen on the web client yet, no way to see on the server when a phrase was last
  replaced, and the phrase is stored on the device in the same local database as the token (no OS keystore).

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

## A delete waits five seconds, and the hold is not a recall

Deleting a message used to leave on the tap, with no confirm and no way back. One slipped finger lost
the message on both sides. Now the client holds the delete for five seconds and shows an undo beside
it; the core still sends nothing until the hold ends, so undo means the delete never went out.

It does not take the message back. The other person already has it, because delivery happens when the
message is sent, not when it is deleted. The hold protects the sender's mistap, not the recipient's
eyes, and the privacy page says so in those words so nobody reads "undo" as "un-send".

The hold lives in each client's delete path rather than in the core, because the core's delete is the
thing that sends and a held send inside the core would need a timer on every platform anyway. Web and
desktop have it; Android and iOS still delete on the tap, and the feature table says which.

On iOS the hold is a timer on the view (`holdDelete`, `ChatViewController.swift`). The first simulator
run of the message menu failed on delete and that put the timer under suspicion; it was not the fault.
The run failed because the assertion asked the other account's core for a row that was edited and
deleted at once, and `mark_deleted` clears the content (`cache.rs`), so no row can ever be in that
state. In the next run the row left the screen after the hold and the delete travelled. The window
was never the problem and nobody should go looking for it again. What is still true is narrower: a
view's timer dies with its view, so the scene now fills the thread, scrolls the held row out of sight
while the five seconds run, and requires the delete to happen anyway; if that fails, the window moves
to the model.

That case was run: 53114210590 (iOS, 2608174) filled the thread with twelve messages, scrolled the
held row out of sight for the five seconds and the delete still happened. So the window stays in the
view, because the recycled-cell case was tested and passed, not because it was expected to.

## A tombstone is bare: a deleted reply does not keep its quote

The iOS delete frame showed the tombstone still carrying the quote chip of the message it answered.
That was not a decision: iOS, Android and the desktop drew the quote on any row with a reply, and
the web alone drew it only on a live message. Decided now, for all four: a deleted message's row is
"message deleted" and nothing else.

The reason is the request itself. A delete asks for a message to stop existing, and the quote is a
fact about that message - who it answered and what it said. Leaving it on the tombstone keeps a piece
of the message the person asked to remove, and in a private messenger the safer reading of the request
is the bare row. Signal's tombstone is bare too, and the spec is Signal-style. What the quote pointed
at still exists, so nothing is lost to the reader: the message it answered is where it was.

The web already behaved this way (`Row.svelte`: the quote sits inside the branch that a deleted row
never takes). iOS (`ChatViewController.swift`), Android (`Chat.kt`) and the desktop (`app.rs`) now
skip the quote when `deleted` is set. The web is the reference for how a row renders: the next render
change should start by asking what the web does.

The Android unit suite covers this and needs the host core built first. `./gradlew testDebugUnitTest`
alone leaves `ChatRenderTest` unable to load `libkokogram_ffi.so`, which is an unrun test rather than
a passing one; `cargo build -p kokogram-ffi` and `-Dkokogram.native.dir=<repo>/target/debug` on the
gradle command runs it. On 23aa8dd that is 124 tests, 0 failures, `ChatRenderTest` included.

## A blocked chat says so where the typing happens

The web client shows a line in the transcript, because that is where its layout puts notices. On iOS
the notice sits in the composer instead: the field is disabled and its placeholder reads "you blocked
<name>". The composer is always on screen, it is where a person who cannot type will look, and a line
in the transcript scrolls away as soon as the chat is long. Unblocking stays on the details screen,
beside the switch that blocked them.

## A display name rides the same envelope as the profile picture

The name is set per account and sent to every chat as its own payload, with a millisecond timestamp,
exactly the way the profile picture travels: newest version wins, an older version that arrives late is
dropped, a send that fails is retried on the next refresh, and a device that signs in later gets it from
the next sync. An empty name clears it. The server never sees it - it is inside the encrypted payload,
like every other message.

Limits are 32 characters, trimmed, with no control characters. A messenger that lets a name hold a line
break can forge a system line in the transcript.

A device that appears after the fact is the awkward case: it missed every name and picture sent before it
existed. Both clients that send - the core and the web engine - now notice when they seal to a device they have
no session with and send the profile picture and the name to that chat again, once, on the next completed
message. The receiving side keeps the newest by timestamp, so the repeat costs nothing when it is not needed.

Clients show the display name where they show a person - chat header, chat list, member list, profile -
and fall back to the username when there is none, so a name is never a blank space. The username stays
visible beside it wherever two people could otherwise be confused, because the username is the identity
and the name is decoration.

## The end-to-end harness waits a minute for its server, and keeps the server's log

The picture test went red once on CI with "server did not start" while every other job passed: the
harness waited ten seconds for a bun server on a cold runner. It now waits a minute and writes the
server's stderr into the test's own directory, so a real failure to boot is readable instead of a
timeout with nothing behind it.

## A rate-limited send is not a lost send

The web client dropped items on the floor when the server's socket limiter pushed back. The server answers a
burst of sends with an error frame carrying the code `rate`, and the client only looked at that frame for the
"this app is too old" case, so the send was neither acknowledged nor refused: it stayed in the outbox until
something else happened to flush again. On a fast machine the burst rarely trips the limiter, which is why the
name test passed locally and failed on a loaded one.

The client now treats that frame the way it already treated a rejected send with the same code: keep the item
queued and try again shortly. Nothing about the message changes, and nothing is retried twice, because the row
only leaves the outbox when the server acknowledges it.

The end-to-end waits also went from fifteen seconds to sixty. A run that reaches the sixty second ceiling is a
bug, not a slow machine: do not raise the number again without finding out why a send took a minute. The budget
exists for a shared runner's jitter, not for a stall. Fifteen was a quiet laptop's budget; a shared
runner is not that, and a real bug fails at the same wait every time rather than drifting between waits, so a
longer budget does not hide one.

## A push to main compiles every client

The Android job was gated to manual runs, so a push to main could carry a Kotlin build that does not compile
and nothing said so. That is not hypothetical: adding a method to the FFI leaves the checked-in uniffi Kotlin
bindings out of date, and Kotlin cannot see the method until that file is regenerated. The job now runs on
every push and pull request, next to the Rust, web and server jobs.

The iOS job stays manual or called by a release. Not for money - the repositories are public and Actions minutes
are free there - but because it needs a macOS runner, takes far longer than everything else, and the macOS queue
is a lottery that would hold up every push. It is a required dependency of the publish job in release.yml, so a
tag cannot ship without an iOS build.

## A wait that ignored what it was asked to wait for

The web end-to-end helper took a page and a selector and passed a timeout to Playwright, but not the options its
callers gave it. Four of those callers ask for something to be *gone* - a removed member's chat row, a taken-back
profile picture, a blocked person's notice. The helper dropped that and waited for the thing to be *visible*.

That inverted the failures. While the row was still there the wait passed instantly, and once the client removed
it quickly the wait hung for a minute on something that was never coming back. So the suite failed when the
product was fast and passed when it was slow, which is why it looked like a slow-runner flake and why it survived
a re-run, a loaded machine and a CPU-throttled browser without ever reproducing.

The helper now forwards the options. The failure that finally explained it was the diagnostic added for exactly
this: on timeout it printed the chat rows, and the removed member's row was already gone - the product had done
its job and the test was asking for it to come back.

## A picture in the chat list, instead of the word for it

Every client used to put the placeholder text "[image]" in the chat list preview. That is the one message type
where a small picture says more than any word, so each client now draws the newest message's picture as a 32
pixel square with rounded corners and drops the word when there is no caption. A caption still shows.

Placement follows what each row already means rather than being identical everywhere. The desktop row has no
avatar, so the picture takes the leading slot where the chat-kind icon was. The web row leads with the person's
avatar, which says who the chat is with, so the picture goes at the trailing edge there. Android and iOS have no
avatar in that row and put it leading, like the desktop.

## The end-to-end harness asks the operating system for a port

The core end-to-end tests used to derive their server port from the process id and the length of each test's tag.
It looked unique and it was not: a runner can already have that port busy, and then bun refuses to bind, the
server never answers, and the test reports "server did not start" - which reads like a slow machine and is
actually a collision. It cost two red runs and a re-run before the harness printed the server's own words,
"Failed to start server. Is port 33272 in use?".

It now binds port zero first, takes the number the operating system hands out, and gives that to the server.

## A release carries only what it is meant to carry

The v0.9.0 release page had a test render on it, `chat-read.png`, because the publish job downloaded every
artifact of the run - including the iOS render artifact that exists so a person can look at what the message cell
draws - and handed all of it to `gh release create`. The file has been deleted from that release.

The publish job now names the three artifacts it wants (linux, android, the unsigned ipa) instead of taking
everything, and a check after the download fails the job if anything that is not a package, an APK or an IPA is
sitting in the directory. A release page is the one place where a stray file is worse than a failed build.

## A control that moves is a control that gets mis-clicked

The chat header's toggles were text buttons whose labels change length - "pin" becomes "unpin", "mute" becomes
"unmute", "archive" becomes "unarchive". Each of those grew its button and pushed everything after it sideways, so
the control under the pointer after a click was not the one that had been there before it. Reaching for unpin could
land on mute, and adding a block control beside them made the problem obvious because my own clicks kept hitting pin.

They now have one fixed width, the width of the longest label, with the text centred inside. The header still fits
at 760 pixels wide, and a control no longer moves when its neighbour changes.

## A face is content, not decoration

The browser drew a person's profile picture in the chat list row and the desktop drew the chat-type icon there, so
the same person looked like two different people depending on which window was open. The row's leading element is
now the person's picture when there is one and the type icon when there is not; a group row keeps its members icon,
because that icon is the only thing in the row that says it is a group. The picture in a last message keeps its
32 pixel square at the end of the row, where the browser already put it.

## Say which half of a notification was seen

A machine with no notification daemon cannot show a bubble, which is not the same as the app never asking. The
desktop now writes the request to its log before it calls the notifier - the title and body it would show, and the
chat and message they are for - so the half that can be checked without a desktop session is checkable, and the
cell says "requested, not displayed" rather than "compile". Compile would have claimed a control nobody had run;
run would have claimed a bubble nobody had seen.

## A search result has to say which one it is

Two identical lines with no time and no marked word make a person read every result to find the one they meant. Both
clients now show who said it, when they said it, and the word that matched, marked in the accent colour. The browser
searches every message this device holds; the desktop searches its own store. A new device has nothing to search
until messages arrive, which is the same rule that keeps a fresh sign-in from seeing old history.

## A send that produces nothing at all is a session problem before it is a feature problem

A picture sent from the desktop left no row in the cache, no entry in the outbox and no error, and the path looked
guilty. It was not: the other account had signed in as a new device, its key had changed, and the desktop refuses to
send anything until that change is accepted. A text message sent a minute later behaved the same way. So when a
send produces nothing at all, check whether *anything* sends before touching the code the last change went through -
a working send leaves a row even when the other side is slow, and a session that cannot send leaves nothing at all.

## A chooser that does not answer must not leave a dead button

The attach button opens a card - the drop hint, a path field, a chooser and send - rather than the chooser alone.
The chooser opens from inside that card, so a desktop with no portal, a chooser that never appears, or one that
comes back empty all leave the person with a working path field and a sentence saying what to do instead.

## A row that says something about now reads it now

A present-tense row - who is online, what a search finds, what a chat holds - is read from the thing that is running,
not from a copy taken when something else happened. Two places needed it: an open search on the desktop and in the
browser kept the results it found when the question was typed, so a message that arrived, was edited or was deleted
while the panel was open left a list pointing at something that had changed. Both now re-run against the store as it
is. The presence set in the core already had this rule - it is cleared the moment the socket drops, because without a
socket nobody's presence is known - and the updater asks GitHub each time rather than trusting a stored tag.

## A job gated on one event runs nothing on another, and says so quietly

The iOS workflow's test job was gated on `pull_request`, and a hand dispatch skipped it. The ipa job was gated the
other way and was cancelled by the runner, so the dispatch reported a failure while nothing had run and nothing had
failed. A skipped job is not a pass and a cancelled one is not a test: gate each job on every event it should serve,
and make the test step fail when it executes no tests, so a workflow cannot go green on nothing.

## Two jobs that list their own setup drift apart

The iOS test job was the packaged job's steps with the packaging removed, and two of the steps it dropped were not
packaging: making `ios/lib` and generating the Swift bindings into `ios/Generated`. It failed twice, once for each,
before it compiled a line of Swift. The setup is now a composite action both jobs call, so there is one place that
knows how to prepare the tree. A copied step list is a second source of truth, and the cost is a dispatch per
difference.

## A message is not one frame

One Send may carry only so many envelopes, and one message to a group is one envelope per target device, so a
group with more devices than the cap was refused whole: 24 devices against a cap of 20 meant nothing went, and
the refusal was read as "sending sometimes fails". The cap belongs to the server, so the server says it in a
`Limits` frame right after `Welcome` and the client keeps that one number; a constant on the client that the
server can move is the same bug with a longer fuse. The client splits the envelopes into frames that fit, every
part covering each device once and carrying the same message id, and the row counts as sent only when the last
part is acked. A refused part is named in the failure and the words stay in the composer, because a
half-delivered message with a cleared field is the worst of both.

## Typing per keystroke spent the connection's frame budget

Typing went out once per keystroke: twelve frames while typing one short message, against a budget of twenty
frames per five seconds on a connection. The send that followed was over budget and came back as a rate error,
which hid the real refusal behind it. One typing frame every three seconds carries the same meaning. When a
limit is shared, the client's chattiness is part of the bug.

## Two clients on one machine share one cache

The desktop client keeps its cache under the config directory, so two copies started the same way open the same
database and fight over it: one signs in, the other signs out from under it, and every reading taken from a
second connection is about whichever file the first one actually opened. Testing two accounts means two displays,
or a second `XDG_CONFIG_HOME`, one client each. `ls -l /proc/<pid>/fd | grep cache` is the one command that says
which database a running client really has open.

## A partly delivered message stays unsent

Splitting a message into frames means a send can be half done: the first part stored, the connection gone before the
second. The row stays in the outbox and keeps saying "sending" until the ack for the last part arrives, because the
one thing a messenger must not do is show a message as sent when a member's device never received it. The retry is
safe by construction: each part has its own client id, the server answers a repeated client id from the copy it
already stored and stores nothing new, and the first copy wins if the two ever disagree. So the retry converges
without duplicating anything, and the only cost of a dropped connection is that the row finishes a moment later.
What it never does is finish early.

The idempotence above rests on one assumption worth naming: a client id identifies a fixed set of bytes. The server
compares only the device set for a repeated id, so a part sent again with the same id and the same devices keeps the
first copy and the newer bytes are dropped. That is right because a part is deterministic ciphertext - the same
message sealed once, sent again unchanged - and it stops being right the moment anything regenerates a part with
different bytes. Whatever does that has to mint a new id, not reuse the old one. The id is the identity of the
bytes, not of the message.

## The register rate limit bites the test suite, not the users

The server allows a handful of registrations per minute per address, which is right for a public server and wrong
for an end-to-end suite that makes two accounts every run. After a few runs in a row signup answers 429 "slow
down" and the suite fails at the recovery-phrase screen with a timeout that says nothing about the cause. The
limiter lives in the server process, so a fresh server on a fresh database is the way to re-run the suite; if a
signup fails and the page shows the landing page instead of the phrase, look at the response before the browser.

## Robolectric cannot answer a keyboard question

The mention picker completes a name when the person taps it, and Tab and Enter complete it for a hardware keyboard.
A Robolectric test types into the field through a synthetic door, so it would pass whatever a phone's keyboard does
with the same screen - which is the one thing worth knowing. If a cell needs to say "a phone's keyboard works with
this", the evidence has to be an emulator run that types through the real input connection, and that is slow enough
to belong on a nightly or a manual run rather than in the main path. A cell that names its evidence and its cadence
- "run on emulator, nightly" - is worth more than one that says run because a unit test exists.

## A device test has to hold state the way the app holds it

The emulator test for the mention picker failed twice before it passed, and both times the app was right and the
harness was wrong. First, the tap on a name moves focus to the chip, and the composer asks for the field back; a
harness that just set the text lost the rest of the sentence. Second, the harness held a bare `String`, so after a
pick the caret stayed where it was and typing landed inside the name; the composer holds a `TextFieldValue` with the
caret at the end. Both are the same shape as the bug the test was written to catch - state held differently in the
test than in the real thing - and both were found by the assertion text rather than by reading the code. When a
device test fails, check what the harness holds before checking what the app does.

## Why the iOS mention cell has no device run

Android got one because its emulator job can host the composer's rules with a plain field and a real text input, and
because a server can be started on the runner for the core test. iOS would need an XCUITest, which launches the app
itself - so it needs a signed-in session against a running server, and a group with a second account in it before a
mention can be typed at all. That is the same shape as the web end-to-end suite, on a simulator, and it is a project
rather than a test added to the existing job. Until it exists the cell says compile and names what it would take,
which is more useful to the next person than a run that means something else.

## An alert from a tab is not the same thing as a push

Web Push carries nothing: the server tells a push service that something happened, and the service worker draws a
generic "New message", because anything more would hand the name and the text to Google or Mozilla. That is the right
shape for an app that is closed, and it is the only shape available then.

A tab that is open already holds the keys, the session and the message on the device. It can say who wrote and what
they said without sending the words anywhere else, so it does, the way the desktop notifier does - and the settings
offer "New message only" for anyone who would rather it did not. Three rules keep it out of the way: nothing while
the person is looking at the tab (the row, the preview and the count in the title already say it), nothing for a
muted chat, and nothing for the note to self.

The harness replaces the browser's `Notification` with one that records what the client asked for, and reports the
tab as hidden, because headless Chromium has no notifier to draw a bubble and no way to put a page behind a window.
So the cell says run with the look unverified: what the client decided, what it asked for and what its click does are
proved; how a real window manager shows it is not.

## The Android screen test hosts the app's screens instead of launching its activity

The device test that signs up and sends a message was written the obvious way first: launch `MainActivity` and drive what
it put on screen. It failed twice, with two different rule shapes, on the same line: "no compose hierarchies found in the
app". The failure message named four possible causes and chose none of them, so the test learned to say more - the
activity's state, how many views its window held, the app's own crash file and the log around it - and the answer was
that the activity was STARTED, with three views in its window, behind the notification permission dialog the app asks for
in `onCreate`, and no composition the compose rule could see.

Hosting the app's own `Root` in the test's composition over the app's own `Model` and core drives the same screens with
the same state, and it is what the cell is about: whether a person can sign up, get past the recovery gate, open a chat,
type and send. What it gives up is the activity's own plumbing - the window, the permission dialog, the intent extras - so
a bug in `MainActivity` itself would not be caught here. That is written beside the test rather than left to be assumed,
and the next thing worth trying is a rule that grants the notification permission before the activity is launched.

## One compose rule per test class

The chat-with-a-person case was written as a second test in `AppFlowTest`, the class that already drives sign up, send,
edit, reply and delete. It failed in a way that named nothing: the second test's composition came up with no login screen
at all, while the first test in the same class had just driven that screen. Two `createComposeRule()` rules in one class
share the process's compose test environment, and the second one did not get a composition of its own; nothing in the app
was wrong.

So the case came out, and the next attempt gave it a class of its own (`PeerChatTest`). That failed the same way, at the
first wait: the login screen never appeared, so the composition was not there. That rules out the two-rules-in-one-class
explanation, because `MentionImeTest`'s three tests each call `setContent` in the same process and all pass - including
after `AppFlowTest`'s composition. What is different about the peer case is that it opens two cores and signs one of them
up with `runBlocking` on the test thread before `setContent`, and that it hosts `KokogramApp` over a `Model` built on a
core of its own rather than the app's. Those are the two things to separate next, one at a time: first a class of its own
that does nothing but host `KokogramApp` over the app's core, then the same with a core of its own, then the peer.

Both probes were then run, in one dispatch, and both failed: hosting `KokogramApp` over the app's own core did not come
up either, so a core of its own is not the cause. `MentionImeTest`'s three tests each set their own content and pass, so it
is not "a second composition in one process" either - it is hosting `KokogramApp` a second time. That is the finding, and
it is where this stops for now: the pin cell is marked harness-blocked and the flag is proved through the core instead
(`CoreDeviceTest.pinningAChatIsKeptByTheServer`), which is weaker evidence and says so in the table. A morning spent on
composition plumbing costs every cell after it, and the composable refactor that came out of this round is what makes
those cells possible at all. The lesson is the one the device tests keep teaching: when a
harness fails at the point where two pieces of machinery meet, the harness is the suspect - the app's own screens were
proven in the test beside it, in the same run.

## The device test sources compile on every push

`ci.yml`'s android job ran `testDebugUnitTest`, which builds the debug variant and the JVM test sources. It never compiled
`androidTest`, so nothing on a push looked at the instrumented tests at all. A pin test that called the core's suspend
`setChatFlags` outside a coroutine therefore sat on main until the nightly emulator run reached it, where the build failed at
`compileDebugAndroidTestKotlin` and the job's own guard reported, correctly, that no test report existed and nothing had run.

The reason the step exists, rather than a note that it was added: a test file that cannot compile sitting on main until the
nightly is a worse failure than the push that exposed it. The push is one red run that names the file and the line; the
nightly is up to a day of main claiming a suite it cannot build, and the next person to touch that source set inherits it.
So the compile belongs on every push, and the rule it enforces is that main's instrumented tests build even when nothing runs
them.

The job now runs `./gradlew compileDebugAndroidTestKotlin` after the JVM tests. It needs no emulator and no device library,
takes about a minute, and compiles exactly the sources the emulator job runs. The step is not allowed to pass by finding
nothing: it counts the source files under `app/src/androidTest` before compiling and the classes the compile produced
afterwards, and fails loudly on either being empty, so a moved directory cannot turn it into a green step that built
nothing - the same failure shape the emulator job's "the tests actually ran" step exists to catch. The rule that follows for
writing them: a core call's `suspend` marker is read off the generated bindings in `uniffi/kokogram_ffi/kokogram_ffi.kt`
before the test is written, because a test that does not compile costs a full emulator run to discover.

## One process per test, and a guard proved on fixtures

Hosting `KokogramApp` a second time in one instrumentation process gives no composition, which is what blocked every
Android screen cell after `AppFlowTest` and pushed the pin cell onto the core alone. The answer is not more plumbing around
composition: it is AndroidX Test Orchestrator, which restarts the app process for each test, so each class gets a process of
its own. `android/app/build.gradle.kts` sets `execution = "ANDROIDX_TEST_ORCHESTRATOR"` and takes
`androidTestUtil("androidx.test:orchestrator:1.6.1")`, and it applies to the device run only.

The cost was checked before it was trusted, in the order the risk sits. The version was read off Google's Maven index rather
than remembered. `ci`'s compile step, which resolves `androidTestUtil`, went green on the push. The emulator run for
abeb480 then executed the same seven tests with none failing, in the same single report file the run had before - so the
report shape did not change, and the guard that had just been made report-shape independent still reads it correctly. That
run's own XML is now `android/ci/fixtures/orchestrator-run-green.xml`, and `android/ci/emulator-report-selftest.sh` runs the
guard against it and against three synthetic cases (a failure in a second file, a report with no testcases, a directory that
does not exist), asserting both the exit code and the sentence. It runs on every push in `ci`, because a guard that is wrong
is a green job that proves nothing, and that mistake has been made here once already.

The pin cell keeps both proofs. `CoreDeviceTest.pinningAChatIsKeptByTheServer` stays even when a screen test drives the same
control: the core test proves the flag and the server, the screen test proves the control a person touches, and the one that
survives a change to the harness is worth keeping.

## The options sheet's switches were never broken

Two emulator runs and a JVM test agreed that a tap on the `pinned` switch in the options sheet did nothing: no flag
reached the core, no error was set, and the switch never read on. That looked like a shipped defect in a control a person
touches, and it was written up as one for a day. It was not. The app was right and the test harness was wrong.

The bisect went further than it needed to, and that is how the answer came out. Every piece of `Sheet` was reproduced in a
copy inside the test - the width cap, the max height, the clip, the real header with `KIcon` and `Label`, the weighted
scrolling body, the body's padding, `navigationBarsPadding`, `BackHandler` - and the copy took the tap while the real sheet
did not, at the same bounds, `Rect(16, 422, 304, 462)`. Stubbing the header out of the real sheet changed nothing; the
theme's corner radius and the `screenHeightDp` cap changed nothing. A copy containing every piece of the sheet and the
real sheet reporting the same rectangle and behaving differently is the point at which the difference has to be outside
the composable.

It was. `SheetPixelsTest` draws the real sheet with Robolectric's native graphics, finds the accent-coloured pill of a
switch that is on, and compares it with the bounds the semantics report: the pill is drawn at `(711, 1704)-(788, 1747)`
inside bounds of `(32, 1686)-(790, 1766)`, in the same view, and the tap flips the switch. The same real sheet, hosted the
same way in `SheetUiTest` with native graphics and a real screen size, takes the tap too. Under Robolectric's default
legacy graphics at 320x470dp, the tap lands on the scrim and closes the sheet instead.

So the harness was mis-delivering the tap: the coordinates the semantics report and the coordinates the injected touch
reaches do not agree for a control inside a bottom-anchored sheet under the default Robolectric setup. On a device the
same mistake had a different symptom - the tap landed on the chat behind the sheet, so nothing happened and the sheet
stayed open - which is why the two looked like one defect.

The rules that come out of it. `SheetUiTest` and `SheetPixelsTest` both run with `@GraphicsMode(NATIVE)` and an explicit
screen qualifier, because a test that aims at a control by its bounds is only meaningful when the harness delivers the
tap to those bounds. `PinScreenTest` hosts a real `ComponentActivity` rather than using `createComposeRule()`. And the
lesson that cost the most: when a control reports a rect, is reported displayed, takes a tap and nothing happens, the
first thing to check is not the control and not its parents - it is whether the tap arrived at all, which a pixel
capture answers in one run and a structural bisect answers in fifteen.

The mirror lesson belongs beside the first. A check that cannot fail is not a check, and this repo has that rule. The
other side of it is worse: a check that can invent a failure sends you to change code that works. This one invented a
failure in a control that was right, and the only reason the app came out unchanged is that the bisect reached the point
where the copy and the original disagreed at the same bounds and the question moved from the code to the harness. So: when
a control is reported displayed, takes a tap and nothing happens, capture the pixels first. One run against fifteen.

The same round answered the morning's open question, and not the way it was framed: the note to self is pinnable.
`CoreDeviceTest.theNoteToSelfChatCanBePinnedToo` sets the flag on the self chat through the core and reads it back in the
state on a device. The screen failure was never about which chat it was.

## App screens stay on the emulator, and the reason is the keystore

The sheet controls can be driven on the JVM (`SheetUiTest`, `SheetPixelsTest`), so the obvious next step was to drive the
screens that need a `Model` the same way and stop paying for emulator runs. That door is shut, and it is worth writing
down why so nobody tries it twice. `Model` needs the app's `App`, and `App.onCreate` builds `Store`, which is an
`EncryptedSharedPreferences` over a `MasterKey` - the AndroidKeyStore. Robolectric does not provide it, so `App` throws
`KeyStoreException` / `NoSuchAlgorithmException` before anything is composed. `AppearanceUiTest` is that attempt, kept as
an `@Ignore` with the message.

The tempting fix is a fallback to plain preferences when the keystore is unavailable. It would make the test pass and it
would also write a session token unencrypted on any device whose keystore fails, which is the opposite of what `Store`
exists for. A test convenience is not a reason to weaken that, so the screens that need a `Model` - appearance, display
name, block, and everything that needs a chat with another person - stay on the emulator, and the JVM route is for the
composables that take their state as parameters.

## A device probe logs to logcat, because nothing else survives

Asking a device test what it saw is harder than it looks, and three runs went into learning where a probe's output can
live. A test's `println` never reaches the JUnit report, and the report XML carries no `system-out` - checked, not
assumed. Writing to the app's own files directory fails because the orchestrator clears the app's data between tests, so
the file is gone before the job reads it. Writing to the test package's directory fails because the instrumentation runs
inside the app's process and `/data/user/0/app.kokogram.test` is not writable from it - the run dies with ENOENT on the
write.

Logcat is the channel that survives all of that. A probe logs under its own tag, and `android-emulator.yml` greps
`adb logcat -d -s KOKOGRAM_PROBE` in a step that runs whether the job passed or failed. That turns a device question from
"fail the test to read the numbers" into one run that stays green, which is the same economics the JVM probes got from
`showStandardStreams`.

Two traps found on the way, both worth knowing before writing another device test. `Espresso.closeSoftKeyboard()` waits
for the root view to take window focus and throws `RootViewWithoutFocusException` here, because the test's window does
not have focus on this emulator - the same shape as the permission dialog that made `AppFlowTest` host the app's screens
instead of launching `MainActivity`. And that missing focus is the best remaining explanation for an injected touch aimed
at a control inside the sheet doing nothing on a device while the same touch works on the JVM.

### What the device probe finally said

One run, one line: `byAction=false (pinned=false) byModel=false (pinned=false) error=null focus=false`. Two answers in
it. The test's window has **no window focus** on this emulator, which is why Espresso's keyboard call waited ten seconds
and threw. And a direct `model.setFlag(chat, pinned = true)` from the test thread, with no control involved at all, never
reaches the core either. **The second reading was withdrawn - the probe behind it was unsound. See "The byModel reading
is withdrawn" below before using it.**

So the device half is the same shape as the JVM half: the harness, not the app. A tap that does not land and a model call
that does not arrive are both symptoms of a test process that is not properly attached to a focused window. The pin
switch is not implicated by any of it, and `PinScreenTest` stays an `@Ignore` with that reason in the message rather than
an accusation against working code.

What would fix it, for the next run that wants a device cell: get the test's window focus before driving anything, assert
it, and only then touch the screen. The permission dialog that made `AppFlowTest` host the app's screens instead of
launching `MainActivity` is the same problem seen from another side, and the fix there - hosting the composables directly
- worked because it never needed focus. A device test that drives real input does need it.

### Taking focus did not fix it, and that narrows it further

`PinScreenTest` now asks the decor view for focus and waits until `hasWindowFocus()` before driving anything. The wait
succeeded - the failure moved from the focus wait to the tap assertion - and the tap still reached nothing. So focus was
not the whole story, and the earlier probe line already said why: a direct `model.setFlag` from the test thread never
reaches the core either. The missing piece is the model's own work, which runs on a coroutine that in this harness is not
being pumped. That is one step upstream of the control, and at the time it looked as if no device test that drives a
`Model` could be trusted until it was fixed - including the four cells that need a chat with another person.

### The audit: that last sentence was too broad, and the evidence was already on main

Before re-opening every device cell, the cells were listed and each was checked against what its test actually does. The
answer is the opposite of the one above, and it matters more than the pin defect:

- Every cell that cites a device test - send, reply, edit, delete, and the emulator job's summary - cites
  `AppFlowTest`, and `AppFlowTest` builds `Model(app)` and drives the app's own screens through it. It is green, in every
  run since it landed. Its assertions are on state only the model's own coroutines can produce: the recovery gate appears
  after `register` is tapped, the message appears after `send` is tapped, the undo strip appears after the delete choice,
  and the tombstone appears five seconds later from a `viewModelScope` job. If model work did not arrive under the rule,
  that test could not pass. It does.
- `PinScreenTest` itself contradicts the same sentence: its `rule.runOnIdle { model.startChat(peer) }` is model work, and
  it succeeds - the chat opens, the header appears, `model.chatId` is set. Only the flag write appeared not to arrive,
  and that probe read the state right after `runOnIdle` without waiting for the launched coroutine, which is the one
  measurement in this arc that could have been taken too early.

So the honest reading is narrower: model work does arrive under the compose rule on this emulator, and what is broken in
`PinScreenTest` is the tap on that switch - the same shape as the JVM half, where the tap was the fault and the app was
not. No feature cell needed re-opening, and none was re-opened. What the audit did produce is a correction to this file,
which is worth more than the four `@Ignore`s: an inference that a whole class of tests is untrustworthy has to be checked
against the tests in that class that are passing, and here one of them was passing on main the whole time.

### The sheet body as a piece that can be proved without the app

The two cells that could only say `compile` on Android - block a person, safety numbers - were stuck for a reason that
had nothing to do with them: they live inside `ChatSheet`, `ChatSheet` takes a `Model`, and `App` cannot come up under
Robolectric because its preferences are encrypted with an `AndroidKeyStore` key that Robolectric does not have. Adding a
plain-preferences fallback to make a test pass would store a session token in the clear, so that door stays shut.

The way through was to move the drawing out rather than the state in: `SafetyNumbers(peer, numbers, keyChanged,
onAccept)` and `BlockAction(peer, blocked, onSet)` in `SheetBody.kt` take four and three parameters, none of them a
`Model`, and `ChatSheet` calls them with what it already had. `SheetBodyTest` draws them inside the real `Sheet` and
reads the screen: the numbers one line per device in groups of five, the line that says who to compare with, no warning
when the key has not changed, the warning and the accept action when it has, and the block action reporting the value
the person asked for rather than the one on screen. Four tests, and the whole suite runs in seconds.

The condition held: the shell stayed thin, `ChatSheet` lost lines rather than gaining a parameter list, and nothing was
threaded through a layer. Where the same trick would need more than a handful of parameters it should not be used - the
next candidate is the members list, which needs the owner, the caller and a callback, and that is the edge of it.

### The byModel reading is withdrawn, and the search is narrower without it

The probe that produced `byModel=false` called `model.setFlag` from `runOnIdle` and read the state straight after it,
without waiting for the coroutine it launches. `act` is `viewModelScope.launch { ... }`, so the work begins after that
block returns, and the read could easily have happened before it. A measurement that cannot outlast the thing it measures
is not evidence, and this one is withdrawn rather than carried: nothing in this file should treat "the model's own work
does not arrive" as a finding, because the passing tests say it does.

What stands, and it is sharper than what the probe suggested: **the tap on that switch does not land, on a window that has
focus, in a harness where model work demonstrably arrives.**

### The bounds are inside the window, so that is not it either

`theSwitchInsideTheSheetSitsInsideTheWindow` ran in the nightly of 6064277 (run 52281111391, ten tests, none failing, one
skipped). It passed, which is the answer this measurement was built to give: the pin switch reports a `boundsInWindow`
the decor view contains, with the window focused, on the screen the ignored tap test drives. A rect behind the navigation
bar or below the bottom of the window would have failed it with the numbers attached; there was nothing to read.

So the switch is on screen where it says it is, and the tap aimed at it still does nothing. What is left is narrower than
it has ever been: the touch itself, and the one thing that differs between the device tests that work and the one that
does not - the rule shape. `AppFlowTest` drives sign-up, send, edit, reply and delete through `createComposeRule()` and
every one of those taps lands; `PinScreenTest` uses `createAndroidComposeRule<ComponentActivity>()`. That is one
question, asked once, on a branch so the nightly keeps meaning what it means.

### Then it is not the harness, and the label has to change

Three ways a semantics click reaches a control and the state still does not change were checked by reading the files,
because they cost nothing and the label depends on them:

1. **The assertion runs before the write lands.** No: the test waits up to twenty seconds with `waitUntil` for the toggle
   to read on. That is the trap the `byModel` probe fell into, in a different place, and it is not this one.
2. **The node carrying the click is a wrapper.** No: `Toggle` puts `toggleable` and the `contentDescription` on the same
   `Row`, so the node `onNodeWithContentDescription("pinned")` resolves to is the control itself, with its own `OnClick`
   action. There is no second node with that description either - the label inside is text, not a description.
3. **The callback writes to a different model.** No: `ChatSheet(model, chat)` is built from `model.state` and the toggle
   calls `m.setFlag(chat.id, ...)` on that same instance, so the write goes to the model the screen renders.

And the input method is not it either: both `PinScreenTest` and the device tests that work use `performClick()`, which
dispatches the `OnClick` semantics action directly. There is no `performTouchInput` in the device tests at all, so a
scroll container cannot be eating a touch stream that was never injected.

That leaves the honest sentence, and it is not "harness-blocked": **a semantics click reaches the pin switch on a device
and the flag does not arrive, where the same click on the same control works on the JVM.** Something in the app's path
from that control to `Model.setFlag` on a device is wrong, or the click is not reaching the callback, and no cause has
been found yet. It is a defect with no cause found, and the features table says that rather than folding it into the
harness.

What is still proved, and is not withdrawn: `SheetUiTest` and `SheetPixelsTest` for the control and its pixels on the
JVM, `CoreDeviceTest.pinningAChatIsKeptByTheServer` and `theNoteToSelfChatCanBePinnedToo` for the flag and the server on
a device. The gap is one link: the control to the model, on a phone. The next run that touches this should probe whether
the callback runs at all (a counter incremented inside the `onValueChange` lambda, reported through a failing assertion),
because that single reading separates "the click never fires" from "the write never lands".

### The probe's own failure line answered the hit-testing question

The first probe run (52292391446 on branch `probe/pin-tap-rule`, artifact 18047584792) failed, and its failure message
carries the screen as it was after the click: the header, the peer, "online", then the sheet's whole body - "safety
numbers", the line about comparing in person, "no devices known yet", "pinned", "muted", "archived", "block ...". A click
that landed on the scrim would have closed the sheet and left the chat behind it. So the click hit the row, the row was
there, the sheet stayed open, and nothing changed: `core pinned=false error=null`.

It did that under `createComposeRule()` too, which is the rule shape `AppFlowTest` drives every working tap through. So
the rule shape is ruled out by the probe itself and not only by `MentionImeTest`, and hit testing is ruled out with it.
What is left is the click action and the write behind it, and the second probe (`hasOnClick`, the toggle state before and
after, whether the sheet is still open, and a second dispatch through `SemanticsActions.OnClick`) is built to name which.

### Both toggles, and the model's own call: the write never arrives

Two more probe runs (52297007614 and 52297477097 on the branch) narrowed it to one sentence:

```
disabled=false hasOnClick=true before=Off clickedLanded=false coreAfterClick=false directLanded=false coreAfterDirect=false toggleAfter=Off error=null
disabled=false hasOnClick=true mutedLanded=false coreMuted=false pinnedClickedLanded=false corePinnedAfterClick=false directLanded=false corePinnedAfterDirect=false toggleAfter=Off error=null
```

Read together: the muted row - the same `Toggle`, the same wiring, one line up - fails exactly as pin does, so this is not
pin's own wiring. And `model.setFlag(chat, pinned = true)` called straight from the test thread, with fifteen seconds of
waiting, does not reach the core either, with `error = null`. Nothing about the click is left in this: the app's own call
to the core does not take effect on that screen, on a device, for any of the three flags.

What the core does with it, from the code: `set_chat_flags` is a server call and nothing else - it POSTs
`/api/chats/{id}/settings` and `api_post` then refreshes the state. The server's handler throws `forbidden` when the chat
is not the caller's. So a failed write should surface as a `CoreError`, which `act` catches into `model.error`, and
`error` is null. A null error with no effect means the coroutine either never ran its body or never came back, and that
is where the next look belongs: `act` is `viewModelScope.launch`, and `api_post` goes through the core's own `run`.

This is now a defect a person would feel - pin, mute and archive all do nothing on a phone - and it is written down as
that rather than as a test problem.

### The server took the write. The screen never showed it.

The server had no request log, so a device run could say nothing about what the app actually sent. It has one now
(`KOKOGRAM_LOG_REQUESTS=1`, off by default because a request log is metadata and this is an end-to-end encrypted
messenger), the emulator job uploads it, and the first run with it (52301196094) answered the question in one line:

```
POST /api/chats/12/settings 200 8.8ms
```

No 4xx or 5xx anywhere in the run's 136 request lines. So the app did send the flag write, the chat was the account's,
the path and method were right, and the server accepted it. What is left is the refresh: the app's own `core.state()`
still said `pinned=false` fifteen seconds later, and the switch stayed off.

That changes the shape of the defect and it is worse in one way than what was written above: pin, mute and archive are
**saved** and **not shown**. A person taps pin, the switch does not move, and the chat is pinned on the server - so it
turns up pinned after the next launch, with nothing on screen having said so. A switch that does nothing is confusing; a
switch that does something and says it did nothing is worse, because the next launch contradicts what the screen showed.

The refresh is the suspect, and the log says where to look: `api_post` posts and then calls `refresh_state`, which is a
`GET /api/state` - and there is no `GET /api/state` line after that POST. So either `refresh_state` returned before it
made the request (it starts with `let Some(s) = self.session() else { return }`), or the future was dropped between the
two. That is a question for the core, and it can be answered by reading rather than by another device run.

### What the 136 lines actually say

The whole log was read line by line, and it separates two things that were being treated as one:

- **The refresh works in general.** Forty `GET /api/state` lines. After each of the two flag writes made by a core call -
  `POST /api/chats/5/settings` from `CoreDeviceTest.theNoteToSelfChatCanBePinnedToo` and `POST /api/chats/9/settings` from
  `pinningAChatIsKeptByTheServer` - a `GET /api/state` follows immediately, twice over. So `api_post`'s refresh is not
  broken; it ran for those.
- **The clicks sent nothing at all.** In the probe's own process (register at line 98, `POST /api/chats` at 107,
  `GET /api/blocks` at 113 as the sheet opened), the muted click and the pinned click produced **no request of any kind**.
  Not a failed one - none. So on a device the `OnClick` semantics action on that toggle runs nothing, while the same
  action on the same control runs the callback on the JVM.
- **The model's own call posted and did not refresh.** The probe's direct `model.setFlag` is the `POST
  /api/chats/12/settings 200` at line 114, and no `GET /api/state` follows it in that process, where the same write from a
  core call is followed by two.

So there are two defects, and only the second one is about state: a click on that toggle does nothing at all on a device,
and a flag write made through `Model` does not refresh where the same write made through the core does. The features cell
keeps both, because a person feels both - the switch does not move, and after the next launch the chat is pinned.

The clicks producing no request also settles what the earlier probes could not: `hasOnClick=true` is true of the node the
test resolves, and invoking that action does nothing. That is a claim about the composition, not about the click, and it
is the next thing to read.

### The no-op click action was not the cause either, and the next lead is sharper

The sheet's `clickable(enabled = false) {}` became a gesture detector (43aa308), which was worth doing on its own - a
click action that does nothing has no business in the tree - and the probe was run again on top of it (run 52309934415).
Same line: every click false, the direct call false, `error=null`. And the server log for that run has **no settings write
from the probe at all** - not from the clicks, and this time not from the direct `model.setFlag` either, where the run
before it had one. So the gesture detector changed nothing, and the probe's own direct call is not even reliable run to
run.

That inconsistency is the useful part. The same run contains `POST /api/chats`, which is `model.startChat` - also an
`act { }` on the same model, in the same process - and it reached the server. Two `act` calls, one arrives and one does
not. So "model work does not arrive in this harness" is wrong for the second time today, and the difference is inside
`Model` rather than in the harness:

```kotlin
fun startChat(name: String) = act { open(core.openChat(name.trim())); newChatOpen = false }
fun setFlag(chat: Long, pinned: Boolean? = null, muted: Boolean? = null, archived: Boolean? = null) =
    act { core.setChatFlags(chat, pinned, muted, archived) }
```

Both are `viewModelScope.launch`, both call a suspend FFI function. The next read is why one reaches the server and the
other does not - starting with whether the FFI wrapper for `setChatFlags` throws on its nullable parameters before
anything is sent. `act`'s catch would turn that into `model.error`, and `model.error` reads null, so if that is what
happens the error is being lost too, and that is its own defect.

Two runs were spent on the click-action hypothesis and it is closed. The lead is now inside `Model.setFlag`.

### Why `model.error` was null, and what that cost

It was not that no error happened. `Model.act` stored a failure as `clean(e)`, and `clean` was
`e.message?.removePrefix("reason=")` - a nullable chain over a property that is null for any exception thrown without a
message. So a call could fail, write nothing, and leave `error` reading `null`, which is exactly what a success looks
like. Every probe in this arc printed `error=null` and was read as "nothing failed", which is how an afternoon went into
looking for a missing request when the honest answer was "a call failed and the app could not say so".

It is now `describeFailure(e: Throwable)`: the message if there is one, the class name and "with no message" if there is
not, never blank and never null. `act` also catches `Throwable` rather than `Exception`, rethrows `CancellationException`
so a closing screen does not raise an error banner, and logs the exception with its stack. `FailureMessageTest` pins the
four cases, including the one that mattered: an exception with no message must still describe itself.

A failure that cannot be told apart from a success is worse than a failure with a bad message, and it is worth fixing
before the defect that produced it, because every diagnosis made in that silence is a guess. The next probe should ask the smallest question that separates the two halves: does
another model call that also goes to the server work in the same screen, on the same device (`setBlocked` is one), and
what does `model.online` say at that moment. If the server-writing calls hang and the local ones work, the coroutine is
the suspect; if everything works but the flags, the flags' own path is.
 That is a tap bug with a narrow search space rather than a
broken harness with a broad one, and it puts the pin cell back in the same family as the JVM half - where the tap was also
the fault and the app was not. The next attempts belong there: the switch's reported bounds against the window on a
device, whether the sheet's own `verticalScroll` is still settling when the tap is injected, and a tap aimed by
coordinates rather than by node. None of them is worth a run until the shared build host is back.

Two tries were the budget and this was one. The second is not worth spending blind: the next thing to try is to pump the
main clock after the interaction (`rule.mainClock.autoAdvance = true` and a `waitForIdle`) and to check whether the app's
coroutine dispatcher runs at all under the compose test rule, which is a different investigation from the control. Until
then the device cells stay `@Ignore`d with their reasons, and the JVM cells - the sheet body's controls, which take their
state as parameters - are the ones that can be proved tonight.

### Three markers in one run: the call starts and never comes back

With the error made visible (0a1b3f6), `Model.setFlag` on a probe branch records three markers into a list the failing
assertion prints - the only channel that survives, since a device test's stdout never reaches the report and `logcat -d`
hangs on this emulator. One run (52315377171) then said it in a line:

```
trace=[entered setFlag(chat=12 pinned=null), act body started,
       entered setFlag(chat=12 pinned=true), act body started,
       entered setFlag(chat=12 pinned=true), act body started]
```

The first pair is the muted click, the second the pinned click, the third the direct call. So the click reaches the model,
the callback fires, the coroutine body starts - three times over - and `setChatFlags returned` never appears for any of
them. The server log for that run has no settings request from that process either.

So the defect is neither a dead control nor a stale model: **the suspend FFI call never returns and never sends**. Every
earlier reading was a symptom of that one fact - no request because the call never got that far, no error because a hang
raises nothing, no state change because nothing came back.

### The likely cause, read out of the core: four blocking threads and one worker

The runtime, from `Core::open`:

```rust
Builder::new_multi_thread().worker_threads(1).max_blocking_threads(4).thread_name("kokogram-core").enable_all().build()
```

One worker thread and **four blocking threads**, and every network call goes through the blocking pool: `api_post`,
`api_get`, `api_put`, the state refresh, the key fetches, the bundle fetch, sign-in - seventeen call sites of
`self.blocking(...)`, each one `spawn_blocking`. A `spawn_blocking` task that cannot get a thread does not fail and does
not time out; it queues, and the future awaiting it waits forever.

That is the shape of everything measured today. Early in a process the pool is free, so sign-up, the first state fetches
and `openChat` all complete - which is why `startChat` reached the server in the same process where the flag write did
not. Once a running app's background work - the websocket, presence, key counts, the appearance and name syncs, the state
polls - occupies those four threads, the next call queues behind them. No request leaves, no error is raised, the
coroutine parks, and the switch does nothing. On the JVM there is no core at all, and in `CoreDeviceTest` the core is bare
with no app driving background work, which is why neither ever saw it.

If that is right, a click on `block` - one more blocking call on the same pool - should hang too, and the app should still
be responsive, because nothing is blocking the UI thread.

The fix is not to raise the number and move on. Four blocking threads for a client that holds a websocket and polls state
is too few by construction, and a long-lived connection has no business occupying a blocking thread at all. Both need
looking at, and the test that fails before the fix is a core test that makes more concurrent calls than there are threads
and asserts they all come back.

### What the runtime can and cannot be blamed for, after looking

Three candidate mechanisms were checked against the code, and two are ruled out:

- **A guard held across an `.await` stalling the single worker.** Scanned every `let x = lock(&...)` in the core for an
  `.await` before the guard drops: five candidates, and all five are guards inside a block that ends before the await.
  Where the future is spawned the compiler enforces this anyway, because a `MutexGuard` across an await is not `Send`.
  Not evidenced.
- **A blocking REST call made directly inside an async task.** Every `rest::` call in the core is wrapped in
  `self.blocking(...)` / `inner.blocking(...)`, which is `spawn_blocking`. None runs on the worker.
- **The pool simply being busy.** `rest` sets a fifteen second timeout on its agent, so a blocked request cannot hold a
  thread forever, and the probe's own window ran about eighty-five seconds after the flags call with no request arriving
  at the server in that time. A pool that was merely busy would have drained inside that window.

What is left is that the single worker thread is not running the spawned task at all - the request never reaches
`spawn_blocking`, so nothing ever queues for a thread. That is a claim about the runtime's driver rather than about the
pool, and it needs instrumentation the app does not have: a watchdog that says whether the runtime's worker is alive at
the moment a call hangs. Adding that to a probe is the next step, and it is a smaller question than another theory.

The negative results are worth keeping: two mechanisms that would each have been a satisfying story are not what happened,
and the next person should not spend the same afternoon on them.

### A full pool now says so, and the runtime has room

Two changes, both because of what the markers showed rather than because of a theory about the pin switch:

- `max_blocking_threads` was 4 and is now `BLOCKING_CAP` = 24, with two worker threads instead of one. Four was not a
  considered number for a client with seventeen blocking call sites plus state polls, and a single worker meant anything
  that stalled it stalled every call.
- `blocking()` takes a slot from a semaphore before spawning, and waits at most five seconds for one. With no slot it
  returns `CoreError::Busy` - "the client is busy; try again" - instead of awaiting a task that may never start. That was
  the actual hazard: `spawn_blocking` does not fail when the pool is full, it queues, and the caller waits with no error
  and no timeout. One stuck closure was enough to stop every network call in the client for good.

`busy_tests::a_call_with_no_free_thread_is_told_the_client_is_busy` holds it: every slot taken, the next call returns
`Busy` after the wait rather than hanging, and it works again once a slot frees. The whole core suite passes here (58
tests) and the FFI crate compiles.

What this does not do is claim to be the cause of the pin switch hang. The probe in flight asks that question directly -
whether a message from the other side still arrives while the flags call is hanging - and until it answers, this is a
hazard removed rather than a defect explained.

### The probe lied in three fields, and the app was right in two of them

A device probe is a measuring instrument, and this one reported absence where it had measured nothing. Worth writing down
because each shape will be tempting again:

- It clicked `onNodeWithContentDescription("block $peer")`. The control is a `TextAction`, which renders a Text label and
  sets no content description, so the selector matched nothing, `performClick` threw, and the throw was swallowed by
  `runCatching` and recorded as "the block did not land". The block row was never touched. A `runCatching` around a click
  and a wait turns "I could not find it" into "it did not work", and those are opposite findings.
- It read `directLanded` and `toggleAfter` after an earlier step had closed the sheet, so the only node left with that
  description was the chat list's pin icon, which has no toggle state to read. Ordering matters in a probe that opens and
  closes things: a reading taken after a close is a reading of a different screen.
- It tested the switch with `onAllNodesWithContentDescription("pinned").any { toggleState == On }`. That description stops
  meaning one node as soon as the chat is pinned, because the chat list then draws its own "pinned" icon. `any` over a
  mixed set reports what the wrong node says.

The rule: a probe field must be able to fail for the reason it claims to test. Name the node, print what it says, and let
the click throw.

### The pool was the cause of the stall - measured three times

Run 52324281969, on main plus the pool change plus the markers: all three settings calls returned (`setChatFlags
returned` after every "act body started"), the server logged `POST /api/chats/12/settings 200` three times where the
earlier run logged no request at all, and a message from the other account arrived (`messageArrived=true`, previously
false).

The identical probe run again (52326157530) said the same thing, and one field got better: `pinnedClickedLanded=true`,
so the switch read On as well. A third run (52327167284) sampled the switch and the core flag together every quarter
second instead of at two different moments, and its first sample already read `core=true nodes=[On/Switch]`: the switch
follows within a quarter of a second. The sheet's switch, its wiring and the FFI copy were all correct the whole time;
the flag simply never came back, because the call never returned.

So pinning a chat works on a device, and the cause was the core's blocking pool. The earlier `pinnedClickedLanded=false`
was the same defect seen through a ten second wait rather than a second defect - which is the argument for sampling one
instant instead of comparing two.

The mechanism, measured rather than argued: a device run of a session that signed in, sent, received and pinned
(`HighWaterProbeTest`, run 52334904581) reported a blocking high-water mark of **3**. So ordinary use held three threads
of the old pool's four, leaving one, while the settings path needs two at a time - the POST and the state refresh that
follows it. A pool of four therefore had one thread of headroom, and a single thread held anywhere else was enough to
queue a call behind a task that would never start.

That last step is inference from the number, not a second measurement: the mark was taken with the pool at 24, where the
same background work holds the same three threads. What is measured is the three; what is inferred is that three of four
is close enough to starve. Both are written here so the next person knows which is which.

Two consequences. `Busy` will essentially never be returned in normal use now - with twenty-four slots and a mark of
three, the guard exists for a case that no longer arises rather than for something a person may meet, and any cell that
mentions it should say so. And the old number explains why this looked like three separate broken switches: the toggles
were simply the first calls made after the burst that filled the last thread, so the feature nearest the edge took the
blame for a pool that was one thread short.

The core alone never had this defect: `settings_calls` runs three settings calls in a row and three at once from three
threads against a real server, and delivery keeps working in both. The stall needed the Android process around the core.

### A fourth probe trap: a wait that could never end

`PinScreenTest.pinningAChatFromTheOptionsSheet` was ignored for a day, and when the cause was fixed the test still had a
flaw of its own that nobody could see, because it never got past its first assertion: it closed the sheet and waited for
every node described "pinned" to disappear. The chat list draws its own "pinned" icon the moment a chat is pinned, so that
wait could never end and the test would have failed on its own harness rather than on the app. The switch is picked out by
its role now, which the list icon does not have.

The rule this adds to the three above: when a control's description can also describe something else on the screen, select
it by what it is (its role), not by its words. And un-ignore a test only after reading what it does when it gets past the
assertion that was failing.

### The class behind five of today's traps: a step whose failure does nothing

Five separate things went wrong the same way today. A probe clicked a content description the control never set, inside
`runCatching`, so a throw became "the block did not land". Two probe fields were read after an earlier step had closed the
sheet, so the screen was a different one. `any { state == On }` over a set of nodes that stopped being one node reported
what the wrong node said. A wait for a description to vanish could never end once the chat list drew its own icon. And a
picture capture swallowed its own exception, so a broken capture read exactly like a missing file.

They are one class: **any step whose failure is recorded by doing nothing will be read as absence rather than as failure,
and absence is the same reading a healthy system gives.** The remedy is always the same and it is not more care: make the
failure write something. The block probe should have let the click throw. The capture writes its message and stack beside
where the picture would go, and deletes it on success so an old error cannot outlive its cause. The composer wait now
carries three facts instead of timing out.

Applied to a measurement, that means: before believing a zero, an empty list or a missing file, ask what the instrument
would have said if it had worked and the answer was the same. If the two are identical, the instrument is not one.

And a related rule about channels, earned the same day: before concluding a channel is unavailable, look at what the
runner already uploads. This project wrote off device logging for weeks - `logcat -d` hangs on this emulator and a test's
stdout never reaches the JUnit report - while the device test runner had been uploading a logcat file per test into
`android-emulator-results` all along. Every number that could not be carried off that emulator, from a high-water mark to a
set of trace markers, could have gone there.

### The channel that does exist: the device runner uploads a logcat per test

Three attempts at a picture off the emulator failed, and the third one taught something worth more than the picture: the
device test runner writes a logcat file **per test** into the results artifact - `logcat-app.kokogram.PinScreenTest-<test
name>.txt`, beside the JUnit XML. So a device test can log a number and the number reaches the artifact, which is the
opposite of what this project believed for weeks (`logcat -d` hangs on this emulator, and a test's stdout does not reach
the report, so both were written off).

What that replaces: `adb pull` cannot read `/sdcard/Android/data` on Android 11+, and `adb exec-out run-as <pkg> cat
<file>` returned nothing at all in the last run - not the picture and not the error file the capture writes beside it, so
the pull path is the suspect rather than the capture. The next instrument logs to logcat and needs no pull at all.

### Two silent mechanisms in one statement

`INSERT OR IGNORE INTO outbox VALUES(?,?,?,?,?,?,NULL,strftime('%s','now'))` had been one column away from doing nothing
for months. Adding a column to that table shifted every value by one position - the client id would land in the chat id -
and because the insert is positional the database had no way to complain, while `OR IGNORE` swallowed whatever it did say.
It surfaced only because the outbox suddenly returned nothing.

Two rules, both cheap:

- Name the columns in every insert into a table this project migrates. Positional binding makes a schema change a silent
  corruption rather than an error.
- Treat `OR IGNORE` as a decision that needs its reason beside it. Where it is there for a duplicate that is expected, say
  so; where it is there to keep a write from failing, it is a failure with the failure removed.

The general shape is the one this file keeps meeting: a write that fails by doing nothing is read as success, and the
absence it leaves behind looks exactly like an empty table that is working.

### A re-run replays the tag's workflow, not main's

The release pipeline was fixed while a tag's run was failing - the IPA made pending-allowed, the notes derived from the
assets that exist. The fix did not apply to that release: re-running a failed tag run uses the workflow file as it was at
the tag, so a tag cut before a pipeline fix keeps the old pipeline forever. The choices are to re-run the old logic until
it passes, or to cut the next patch and let the fix take effect there. Nothing moves a tag.

The same day taught the second half: GitHub abandons a macOS job with "was not acquired by Runner of type hosted" when
arm64 capacity runs out, and reports it as abandoned rather than cancelled - so a check keyed on "cancelled" misses the
case it was written for. An artifact that depends on a lottery is pending-allowed: required means the release refuses and
names what is missing, pending means it ships and the notes say so from the asset list itself.

### Presence, audited at every place it is drawn

The chat header drew this phone's own connection beside the other person's name. That was one call site, so the whole
family was checked the same day - whose state is it, and where did it come from:

| Where | Draws | Source | Verdict |
| --- | --- | --- | --- |
| Android chat header | dot + "online" | was `m.online` (this phone) | **was wrong**, now the core's peer presence, and nothing when unknown |
| Android chat list row (`PresenceDot`) | dot | `m.userOnline(peer)` | correct |
| Android chat options sheet | "online" / "offline" | `m.userOnline(peer)` | correct |
| Android account row | dot + "online" / "offline" | `m.online` | correct: it sits under your own name, so it is your state |
| Web chat row and profile | dot, "online now" / "offline" | `store.isOnline(name)`, which asks the engine for anyone but you | correct |
| iOS account header | "online" / "offline" | `core.isOnline()` | correct: your own header |

The rule the family comes down to: a screen may draw a fact about another person only from the core's peer presence, and
when that is unknown it draws nothing. A dot that means "I am connected" is a fact about this device and may only appear
where it is obviously about this device.

### Which lifecycle signal a client reports, and why the receipt is dropped rather than guessed

A read receipt is a claim about a person, so the only honest source for it is the client's own statement that it is on
screen. Each client reports the signal its platform actually has, and none of them infers visibility:

| Client | Off screen | Back on screen | Back-on-screen read |
| --- | --- | --- | --- |
| Android | `onStop` | `onStart` | `setForeground` in `onStart` |
| Web | `visibilitychange` -> `hidden` | `visibilitychange` -> `visible` | `setVisible(true)` marks the open chat read |
| iOS | `applicationWillResignActive` | `applicationDidBecomeActive` | reload on `didBecomeActive`, visible set first |

`willResignActive` rather than `didEnterBackground` on iOS because the app stops being on screen earlier than it stops
running: the app switcher, the notification shade and an incoming call all leave it off screen while it is still in the
foreground state, and a receipt sent there would be a claim nobody made. The cost of the stricter signal is a receipt
delayed by a moment, which is the cheap direction to be wrong in.

When a client cannot report visibility at all, the fallback is to send no receipt rather than to guess one.

### Muting silences the sound, not the count

A muted chat keeps its unread count, drawn quietly. The alternative - hiding the count - makes an unread chat look empty,
and a chat list that under-reports what is waiting is worse than a badge that is too loud. The design note already said
this; the web followed it and the three other clients did not. The count is a fact about the conversation, the sound is a
preference about the reader, and only the second one is what a mute switch is for.

### The typing window must outlive the frame spacing

The receiver's window is not a guess about how long people type; it is a bound on the gap between frames. The core sends
at most one typing frame every three seconds, so any window at or below three seconds will expire before the next frame
arrives and the line will drop out while someone is still typing. Five seconds - what the web, the desktop and iOS use -
leaves room for latency on top of the spacing. One number for every client, named where it is set, with the spacing it has
to clear written beside it.

### Archiving hides a chat; it must never lose one

Every client that can archive has to be able to show what it archived, on the same screen the archive control is reached
from. Hiding without a way to ask is a one-way door, and the door that remained - the options sheet inside the chat - is
behind the thing that disappeared. The rule: if a screen offers archive, the list it hides from offers the archived
section, and each row in that section carries the control that restores it.

### The chat list order, and where the fact comes from

Order is: the note to self, then pinned, then the most recently active, then creation order. The note to self is first by
identity, not by luck - it is pinned by what it is, not by when it was made.

The last-activity fact belongs to the server, because only the server sees every message and only the server keeps a
record that outlives delivery. It cannot be derived from the mailbox (rows are deleted once a device has them) and it must
not be derived from a client's cache (each client would hold a different answer, and the one with an empty cache would
claim the chat never moved). A client that has no last activity for a chat keeps creation order inside that group rather
than guessing.

The field is additive: a chat with no activity serializes without it, and a client that does not know the field shows what
it showed before.

### Unread is a query, never a counter

The unread badge is computed from the message cache each time it is drawn: other people's messages in that chat, not
deleted, past the read marker. A stored counter would be one write away from disagreeing with the messages it describes,
and a badge that outlives its messages is a screen asserting something it does not know. If this ever needs to be faster,
cache the query's result with the cache version as its key, never a number maintained by hand.

### A connection word is about this device, and it follows the core

Any screen that says "online" or "offline" about the connection is saying something about this device, and it must say
whose it is. The value is read from the core when the screen draws and again every time the core reports `Connected` or
`Disconnected` - never captured once when a view is built, because a header is not rebuilt on every event and a stale
"online" is a claim about a socket that may be gone. Peer presence is a separate fact and comes from `user_online` alone.

### A screen without a session is a screen that has to go

When the core reports `SignedOut`, every client returns to the sign-in screen and shows the reason the core gave. A chat
list with no session behind it draws a state the client cannot back: it looks like a working messenger and none of its
controls can work. The reason is shown because the person did not ask to be signed out and deserves to know why.

### A launch that holds a session opens on the chats

The core restores the account from its own store, so a client that opens on a sign-in form is asking for a password the
device does not need - and the messages it still owes only move once the app is on the list. Every client resumes:
Android restores its token before the first screen, and the desktop and the web resume from the store they open with. iOS
did not, and on 2026-12-31 a scene found it: a seeded relaunch sat on the form for ninety seconds while the notice it was
waiting for belonged to a screen that never loaded.

The rule in the other direction is unchanged and not in conflict: when the core reports `SignedOut` there is no session
left to resume, so the client returns to the sign-in screen with the reason the core gave.

### A missing record is not a bad state

A record that is absent is evidence that nothing has happened yet, not evidence that something went wrong, and a check that
defaults to the alarming reading fires on every fresh install, every migration and every wipe. On 2026-12-31 a brand-new
account was told its queue could not be sealed, about messages it had never queued: signing up wipes the store, including
the queue-seal record, and `queue_sealed` reads a missing record as "cannot confirm". The line was right for a file that
should have had a record and did not; it was wrong for a file that had just been emptied.

The rule: a warning fires only on a state something actually observed, and a store that has just been emptied is a state to
write down rather than a state to warn about - `clear_all` now writes the seal record the open would have written. Where a
missing record really is alarming, the code that reads it says why, and it does not borrow the alarm of a case it cannot
tell apart.

### A generated sentence that can be false is worse than no sentence

A line nobody wrote is trusted precisely because it was derived rather than chosen, so a derived line that can be wrong is
worse than silence: the reader has no reason to doubt it. On 0.12.59 the release workflow appended "the macOS runner that
builds it was not available" to a page whose packaged app had not built because the tree did not compile in Release - a
sentence that was false the moment it was written, produced by a job that could not know.

The rule: generate a sentence only from something the generator can see. That job could see that `dist/` held no `.ipa` and
nothing else, so it now says nothing, and the sentence is written by the one job that knows the packaged-app job's outcome -
which asks the release's own asset list first, because that is what a reader sees. It is the same family as a check that
cannot fail: a claim that cannot be wrong because nothing checks it.

### A marker records an effect, so it is written after the effect

Anything that records "this was shown", "this was told" or "this was delivered" is a claim about something that happened,
and a claim written before the thing happened is a claim the code cannot back. The mark goes in the completion of the
effect, and only when the effect is the thing that actually happened: the alert's presentation completion checks that the
alert is what ended up presented, the send's mark waits for the send's answer, the screen's mark waits for the screen.

Three cases on 2026-12-31 were this one defect in three layers - a wait another screen could satisfy, a notice marked told
when the presentation was only asked for (so an account spent its one notice on a line nobody saw), and a marker trusted
before the screen had settled. Each looked right where it was written, because each sat next to its effect rather than
after it. The check for a new marker is two questions: which completion could this move into, and what does it read there
to know the effect happened?

### A scene's instrument must not destroy its evidence, and a fixture must build a state the app cannot leave

Two ways a scene can lie, both found by the queue-notice scene on 2026-12-31, each after a run that looked like the app
failing.

XCTest treats an alert presented by the app under test as an interruption: the default handler taps its cancel button the
moment any other query runs against the app. Three runs asked for a label, found nothing, and had the app's own
queue-check reading `shown=true` - the alert had been presented and the harness dismissed it before the assertion could
read it. A test that is about an alert asks for the alert: `app.alerts`, its static texts, a photograph while it is up, and
a dismissal the test performs itself.

And a fixture must build a state the app cannot leave on its own. The seeded queued row was written for chat 1, the
notes-to-self chat, and the queue sent it within seconds: `unsealed_rows` was 1 when the fixture seeded and 0 when the
notice was read, so the line on screen was about a missing marker and nothing else. The desktop drive this fixture comes
from has no server, so its row simply stays queued; a scene running against a live server has to seed a row the app cannot
send. The run now fails by name when the queue-check does not report one unsealed row, which is what makes a green scene
mean it photographed what the fixture built.

### A message that is held or dropped has to be said out loud, on whatever screen the person is on

A changed safety number holds everything to that person; a message that will not decrypt is dropped. Silence in either
case looks like a conversation where nobody is writing, which is the worst possible reading of a delivered message that
was thrown away. So both are announced from the screen that is always alive - the chat list - rather than from the chat
screen that only exists while one conversation is open, and the announcement names the person and offers to open that
chat.

### The update bar lives where updates live

An update check is not a conversation, so it is not drawn over the chat list: it belongs in Settings beside the switch
that turns it on. A strip across the top of the app can cover the thing the app is for, and the person did not ask for it.

A failed update says what a person can act on, and offers "retry" only when retrying can change the answer. Failures that
cannot change - a release with no Android build, a release with no checksum file - say so plainly and offer only dismiss.

### Read the file name from the release, never assume it

The Android updater asked for `app-release.apk` and every release ships `kokogram-<version>-android-arm64.apk`, so the
check failed for every user and the app could never update itself. A published release describes its own contents in
SHA256SUMS; the app now finds its asset there, and uses that name for the download too. Any name a build has to know
should come from the artifact that lists it.

### Asset names carry the version, so match them by suffix

Every release ships `kokogram-<version>-<platform>`, and both updaters originally looked for an unversioned name that no
release has ever contained: Android asked for `app-release.apk` and errored on every check, the desktop asked for
`kokogram-x86_64.AppImage` and silently degraded to a link. Both find their file by suffix now, and the checksum is looked
up under the name that was actually found. When a name has to be known in advance, match the part that does not change.

### Two engines, so the mute decision is made twice - in the same place both times

The web does not run `kokogram-client-core`. `web/src/lib/engine.ts` is a second implementation of the same design in
TypeScript, with its own socket, state and events, which is why the core's `chat_muted` guard does nothing for a browser
tab. The web was quiet for a muted chat anyway, but from the screen that draws the alert rather than from the engine that
raises it - right by accident, and the opposite of where the core decides.

A notification is the sound a muted chat must not make, so the client that raises it decides, and the screen that draws it
does not get a second opinion to get wrong. Both engines now raise no `notify` for a muted chat, with the same rule (a chat
the client does not know about is not muted: silence needs a reason), and both are tested by muting, sending, and checking
the count moved while the alert did not, then unmuting and checking the alert returns. Where a client has its own engine,
a decision made in the core is not a decision that client has made.

### A message that cannot be opened is held, never acknowledged away

A changed key is the moment a message is most likely to be real and least likely to be trusted. Acknowledging it and
dropping it means the server deletes its only copy, and the person is left with a conversation that looks quiet while
something was sent to them. So an envelope that fails on a key change stays unacknowledged and held in memory: the server
still has it if the tab reloads first, and accepting the new number opens it at once. The same rule the phone and the
desktop follow, for the same reason.

### Undelivered mail expires, and the window is a number, not a secret

A message to a device that never comes back - a phone that was reinstalled, a laptop that was wiped - sits in that device's
mailbox until something collects it. Left alone it would sit there forever, so it expires: thirty days by default, swept
hourly, and the window is `KOKOGRAM_MAILBOX_DAYS` for a deployment that wants a different one. A value that is not a whole
number of days is refused at startup rather than guessed at, because a typo that silently kept mail for a year, or for none,
is worse than a server that will not start.

Expiry changes nothing a sender is told. The only marker a sender's client draws is "read", and that comes from the
recipient's own client sending a receipt - no client claims delivery to a device, so nothing becomes less true when a
mailbox is swept. What it does mean is that mail can be dropped without the person ever being told it existed, which is why
a new device says so once, on the account that has older devices.

## A new device says once that the account has another one

The server keeps a message for a device that has not taken it yet, and the sweep drops what is left after
`KOKOGRAM_MAILBOX_DAYS`. Nothing tells the person on the new device that those messages were ever there, so the one place
that can say it is the new device itself, at the moment it learns who else is on the account.

Both clients ask the server for the account's device list once, when a session comes up, and show one dismissible line if
the list holds a device that is not this one. The line says what actually happens: messages sent to that device are not
copied here, so if it is gone, some may never arrive. It is not shown twice on the same device for the same account (the
mark is per account, kept on the device), and it is not shown at all when the server cannot be asked - a wrong warning
about a device the person does not have is worse than the silence it warns about.

The rule is one function per client (`web/src/lib/devices.ts`, `android/.../Devices.kt`), tested without a browser or a
device. It is the client's to decide because only the client knows whether it has already said it.

iOS carries the same rule, in the same words, drawn as an alert when the chat list opens. It is compile-only: the iOS
client has never been run against a server here, so the nightly build proves it compiles and nothing proves the screen.
That is the label every iOS change carries, and leaving iOS out would mean it never gets anything.

The desktop is a client of its own (`kokogram-ui`), not the web client in a window: the new-device line had to be written
there too, which is how it was found that 0.12.16's notes claimed the desktop inherited it. It now asks the server for the
device list when a session comes up, keeps the per-account mark beside its other flags in the data directory, and draws the
line above the chats with the same words as the other clients.

## A connection event is not a liveness signal, and it clears nothing

The desktop's `Event::Connected` is emitted once per welcome frame on a live socket. It is not a poll and it is not a
heartbeat, and the code now says so where the event is declared, because the first thing hung off it was wrong: it cleared
the notice field, on the theory that a toast about a lost connection should go when the connection returns. No client here
raises a connection-lost toast, so the clearing did nothing except erase real errors, and it did it constantly.

Constantly because of a second defect underneath: the subscription key hashed the address of the `CoreKey` value built
beside the core rather than the core, so the key changed on nearly every view and iced rebuilt the event stream each time.
Each rebuild re-sent `Connected` for a core that was already online. A 35 second drive counted 1012 of them while the core's
own log recorded one connect and no welcome replay. The key is the core's identity now.

The rule that follows: a toast leaves when its time is up, when the person dismisses it, or on Esc. Nothing else in the app
clears one. If a future notice really is about the connection, it gets its own field, not this one.

## A harness that counts rows must exclude the rows it created

The desktop presence drive asks the server whether the desktop signed in: it logs in as the account, reads the device list
and waits for one more device than before. That probe login is itself a device. Counted, the check passes on the harness's
own footprint - it would go green with the desktop still sitting on a login screen, which is the same class of mistake as a
check that compares against the value it typed instead of the value it read back.

The probe names itself `harness-probe` and is filtered out of the count. The rule: any harness that counts rows must exclude
the rows the harness itself created, or the count means nothing. The same drive also had a `check()` it never called, so its
exit code was zero whatever happened; a dead assertion is worse than a missing one because it prints a pass.

## A queued macOS job on this account is abandoned after about fifteen minutes

Four iOS jobs were queued on 2026-12-29 and none of them ever saw a runner:

| job | queued | abandoned |
| --- | --- | --- |
| ios tests, run 52549281566 (hand dispatch) | 15:11:01 | 15:26:02 |
| ios tests, run 52554329234 (hand dispatch) | 15:37:37 | 15:53:07 |
| ios tests, run 52559253268 (push to ios-e2e-check) | 16:03:52 | 16:18:52 |
| ios compile, run 52555647687 (push to main) | 15:44:42 | 16:01:17 |

GitHub's own word for the last one is "abandoned"; the jobs API reports `cancelled`. It is not a concurrency group: the only
`concurrency:` in the repository is in ci.yml, scoped to ci runs, and no run started within minutes of any of these kills.
It is not the runner label either: macos-15 ran a compile and a full iOS build earlier the same day, and the label is in the
current hosted image list.

What it means in practice: a macOS job that has not started in a quarter of an hour is already dead, and waiting for it
accumulates nothing. The way through is to have the queue empty and to catch a free slot within that window; two compile
runs did exactly that, starting within a minute. A dispatch that sits in a queue behind other work will not survive.

The guard job added the same day turns that failure into a red run rather than a green tick with nothing in it:
`compile=abandoned tests=skipped ipa=skipped`, `jobs that ran: 0`, exit 1.

## A refusal to make a chat lives in the card, not in a toast

A chat the server refuses to create has no screen to be refused on: there is no chat, so there is nowhere for a sentence to
sit for as long as it is true, the way a block sits in a blocked conversation. The card that asked for the chat is the only
thing on screen that is about that chat, so the refusal goes there, with the name still in the field, and the card stays
until the chat exists or the person dismisses it.

The card's own close control is the only way out while it holds a refusal: a click beside it and Esc are ignored in that
one state. A stray click is not a decision, and it was the easiest way to lose the only sentence the person was given.

That last part is a choice worth naming: dismissing the card leaves nothing behind, and the next message a person writes
goes wherever they are, which is their own chat if that is where they were. The alternative - a row in the chat list for a
chat that could not be created - was considered and not built. It would put a permanent object on screen for a transient
failure, and the person dismissing the card is the closest thing to a decision the app can read from them.


## Releases are cut by `scripts/cut-release.sh`, not by hand

2026-12-29. 0.12.25 failed every build job because the version bump was committed without refreshing `Cargo.lock`, and CI
builds with `--locked`. The rule "check the locked build before tagging" was written down after that and is worth nothing
as a rule: the check has to be in the path that creates the tag. The script bumps the version, refreshes the lock, runs
`cargo build --locked -p kokogram-client` and `cargo test -p kokogram-ui`, and only then commits, tags and pushes. A
version bump that forgets the lock now fails while the failure is still free.

The same evening also settled two smaller things: a release run can be cancelled before it publishes when the commit
carries a sentence known to be wrong (0.12.24), and a cancelled or failed tag is never moved or reused - the next version
carries the work, and CHANGELOG and docs/release-notes.md say which tag was abandoned and why.

## The privacy switches start off, not on

The three privacy settings decide what this device sends: presence, read receipts and typing indicators. The client keeps
them in memory and reads them from the account when a session starts. That read can fail, and until 0.12.37 the failure
left the memory at its defaults, all on - so a device that started without a server sent read receipts and typing
indicators the person had turned off, and the Settings card drew those defaults as the account's.

The defaults are all off now: nothing is sent until the account says otherwise. The cost is that a person whose account has
these on, starting while the server is unreachable, sends nothing of that kind until the next successful read. That is the
right way round for a privacy switch - the wrong way round spends someone's choice, and the card says why the switches read
off ("could not ask the server which settings this account has"), so it is not a mystery.
## The Android session token is written synchronously

Android is the only client that keeps the session token outside the core: it opens the core with `persist_token = false`
and stores the token itself in Keystore-backed preferences, because the core's own store is a plain file. iOS opens the
core with `persist_token = true` and has no equivalent path.

That store wrote with `apply()`, which hands the write to a background thread. Run 52773586176 measured what that costs:
the online half signed in, wrote a 64-character token, and the next process found an empty store - the process had been
stopped before the write reached disk. On a phone the same thing happens to a person who signs in and has the app killed
or crash a moment later: they open it to a login screen with no explanation, and nothing in the app can tell them the
session was written but never saved.

`Store.save` and `Store.clear` now use `commit()`. A token is written once at sign-in and cleared once at sign-out, so the
few milliseconds a synchronous write costs are the cheapest thing in the app, and a sign-out that did not reach disk would
leave a session behind - the same mistake in the other direction.

## A change is queued before it is applied

`delete` and `edit` used to apply the change locally and then drop the queue result (`let _ = ...queue(...)`). Offline that
is right - the queue stores the row and the change lands when the connection is back - but it also swallowed the one
failure that matters: an outbox that cannot take the row (a full disk, a corrupt database). The message was then gone
from this screen and had never been sent anywhere, and nothing said so.

Both now queue first and apply only if the queue took the row. The failure surfaces where the action was taken, in words
the clients already use ("that message was not deleted: <reason>"), and the message stays where it was. The ordering is
the whole fix: the local state follows the durable one, never the other way round.

The same ordering question is why a queued delete needed a way to be seen: the queue is the only place that knows the
delete has not gone out. The core answers `pending_deletes(chat_id)` from the outbox rows themselves, so the row's line
clears when the queue drains rather than when a timer says it should, and the web and the desktop both say "still going
out" from that answer.

## A refused message has one surface, and it is the row

The desktop drew a message the server refused as a row saying "not sent" with a "try again" button, and also put the words
back in the composer with "Message not sent: ..." under them. That is two live copies of one unsent message on screen at
once: while it stays refused, a person can edit the field or press the button and the two copies disagree about what is
being sent, and a stray Enter sends the message a second time. Clearing the field when a retry worked fixed the symptom and
left the state that makes it possible.

The row is the surface. It is where the message is and where the person is looking when they realise it did not go, it is
what the other clients and other messengers do, and it keeps one copy of the words. So the field is not refilled when the
server refuses a message; the composer keeps the reason, in the place the typing happens, and that sentence is sticky and
goes when the message does. The one case where the words stay in the field is a refusal that comes back from the core
before the message reaches the outbox - there is no row to hold them, so `draft_taken` keeps them where they are.

The cost is that a person who wanted to fix a word and send again has to select the text in the row instead of finding it
in the field. That is the trade the other messengers made too, and the alternative is two copies that can disagree.

## A message waiting for a device is a wait, not a failure, and it can be taken back

A message to someone who has never signed in on a device came back from `prepare()` as `Prep::Fail`, so `fail_outbox`
marked the row failed, the screen drew "not sent" in the danger colour with a "try again" that could never work, and the
banner said "Message not sent: alice has no device that can receive encrypted messages yet". Nothing had failed: there was
no device to encrypt to yet, and the message would go the moment there was one.

The third state is `Prep::Wait(reason)`. The row stays queued, keeps its place in the flush, and carries the reason in its
own column rather than in `failed`. The screen draws it as "waiting" in the quiet colour with the reason in a person's
words - "this will go when alice opens Kokogram on a device" - and no retry, because pressing cannot help. It resolves by
itself when a device appears, because the flush tries it again on every kick. If the reason can never stop being true, that
is a failure and has to become one explicitly rather than sitting there.

A waiting message can neither go nor be retried, so it also has to be removable: the row carries "delete", which drops it
from the outbox and the chat. A message that can neither send nor be deleted is worse than one that failed, because a
failure is at least over.

On what the wait means for the message itself: nothing new, and that is checked rather than assumed. `queue()` stores the
payload - the plaintext `Payload::Msg` with the text in it - in the outbox table, and it is sealed per device only at
flush time. So every queued message already sits there in the clear until it sends, offline queues included; a waiting
message is the same thing for longer. What the wait changes is that "for longer" can now mean for ever, which is why the
delete control is part of the state rather than an extra.

## The outbox holds message text in the clear: the options, and what I would pick (not decided)

The fact, since it is easy to assume otherwise: `queue()` writes the payload - the message text itself - into the outbox
table as plain JSON, and it is sealed for each device only when the flush sends it. So the text of anything queued, offline
or waiting for someone who has not installed the app, sits in a SQLite file in the clear until it goes. The owner-only key
described in `docs/crypto.md` protects the identity and session pickles, not the outbox. The database file is now created
0600 and the data directory is 0700, so another local user cannot reach it, but a copy of the file is readable, and a
backup of it is readable.

This is not a decision to make by accident, so here are the options and their costs. None of them is a fix for a
compromised unlocked device: nothing in this list defends against malware running as the user while the app is open, and
`docs/crypto.md` already says so.

1. **Leave it, documented.** The state today, with the correction `docs/crypto.md` now carries and the sentence that goes
   into the next release notes. Costs nothing to build, risks nothing new, and leaves the queue as the one place a message
   is readable at rest.
2. **Encrypt the payload column with the storage key.** AES-GCM under a key derived from the same `storage.key` that
   protects the crypto state. A copied database file then opens nothing, which is the same guarantee the crypto state
   already has - the consistency the documentation lacked. It costs a migration of existing rows, and it means the queue
   can no longer be read by anything that does not hold the key, including a support path that reads the database today
   (there is none, but it should be said out loud). The key sits beside the database, so it protects the file, not the
   machine.
3. **Keep the message only in memory and require the app to be open.** A message written while offline is lost when the app
   closes. That is not a messenger, and it is not on the table.
4. **Wrap the storage key in the OS keystore** - Android Keystore, iOS Keychain, the desktop's secure storage - which is
   the target `docs/crypto.md` already names for the crypto state. This is option 2 with a better key: a copied database
   and a copied key file are both useless. It costs a keystore implementation per platform and a migration for installs
   that already have a key file.

**What I would pick:** option 2 now, as a step toward option 4, because it makes the queue exactly as protected as the
crypto state and closes the gap the documentation had to admit. It is small, it is testable (a database read without the
key shows no message text), and it does not change what the waiting row means: the core can still decrypt what it queued,
which is what sealing later needs.

Not decided here, and not started: this is a decision for the person whose messages they are.

## Which events redraw what, swept after the phone found a state nothing drew

The emulator scene failed with the row saying "sending" for twenty seconds after the core had already decided there was
nobody to send to. The core had emitted `OutboxChanged` with the reason; the Android app updated its pending list on that
event, but the row reads its reason through a different piece of state, so nothing redrew it. The same shape can hide
anywhere a value changes and a reader is subscribed to something else that happens to fire nearby, so every event the core
emits was read against what draws the state it changes. This is the list, and where each one lands:

| Event | What it changes | What redraws it |
| --- | --- | --- |
| `StateChanged` | chats, unread, the whole state | Android `refresh()` (bumps the tick), iOS list `reload()`, desktop `state` + `first_chat` |
| `MessagesChanged` | messages of a chat, previews, unread | Android tick + `reload()` for the open chat, iOS list and chat `reload()`, desktop `refresh_msgs()` |
| `OutboxChanged` | the queue: pending rows, their waiting reason, pending deletes, previews | Android: the tick and the pending list (the gap found); iOS chat `reload()`; desktop `refresh_pending_deletes()` and the queue is read on every draw |
| `ChatRead` | unread counts | Android tick, iOS list `reload()` |
| `Receipt` | the other person's read mark | Android `peerRead`, iOS chat `reload()`, desktop `peer_read` |
| `Typing` | the typing line | all three set it directly |
| `PresenceChanged` | who is online | Android presence tick, desktop reads it on every draw, iOS `refreshStatus()` on connected/disconnected |
| `SendFailed` | the row's refusal, the notice | Android `error` + pending list, iOS chat `reload()`, desktop sets the row's reason |
| `KeyChanged` / `DecryptFailed` | the warning | all three set a notice |
| `Notify` | a notification | Android `ConnectionService`, iOS `Alerts`, desktop the notifier |
| `SignedOut` | the whole screen | all three |

What the sweep found: one gap, on Android, now fixed. Nothing else read the wrong thing. The rule it leaves behind, for the
next event added: a value that a screen reads has to be read through the same state the event that changes it touches - not
a different tick that happens to fire nearby, and not a value read once when the row was built.

## The queue seal lives in the crypto crate, and the nonce is the caller's

The web client keeps a queue of messages that have not gone out yet and was writing it in the clear, because the seal
construction was private to `kokogram-client-core` and the browser only loads the crypto crate. Copying it into TypeScript
would have meant two implementations of one on-disk format, the second written by reading the first, and a row written by
one client that the other cannot open.

So the derivation, the nonce length, the cipher, the format prefix and the read path moved into `kokogram-crypto::seal`,
and the core calls them. The browser reaches the same functions through the wasm build.

The nonce is a parameter rather than drawn inside the function, because the wasm build has no operating-system randomness
and the page supplies it from its own generator. The native clients still take theirs from the operating system, in the
core. The function refuses an all-zero nonce, which is what a caller that forgot to fill it in passes.

The move was checked rather than trusted: the subkey for a storage key of `[7u8; 32]` is pinned by value, and a row sealed
by the build before the move is pinned by its exact string and must still open to its words. Both crates carry those
numbers, so a move that changed the derivation, the cipher, the nonce length, the associated data or the prefix fails a
test instead of making a shipped queue unreadable.

## The Kotlin binding is generated from a default-features build

The Android job builds `kokogram-ffi` with default features, where every server call is async. The `blocking` feature
exists for the Swift binding, which needs no Swift concurrency. Regenerating the Kotlin binding from a `bindgen,blocking`
build produced a file that compiles, ships and then dies in `Application.onCreate` with "UniFFI API checksum mismatch"
before a single test runs, because the interface checksums no longer match the library in the apk.

The Kotlin binding is generated from a default-features build (`cargo build -p kokogram-ffi --locked`, then the bindgen
binary). The Swift binding is the only one generated with `blocking`.

## A UI test's fixture has to be in place when the screen reads the state

The first version of the iOS queue-notice test seeded an unsealed row at launch and then signed a new account up. Signing
up for an account that is not the last one on the device wipes the previous account's data, so the seeded row was gone
before the chat list asked the core whether its queue was sealed - the core answered "sealed", and silence was the correct
answer to the state the test had actually produced. The fixture now goes in on a second launch, after the account exists.

The pair of tests is the point: one asserts the line appears in the state, the other asserts the same app says nothing
when the queue is sealed. Without the second, a line that was always on would pass the first.

## A release needs the web workflow, and `needs` is not a gate

0.12.56 was published from a tree whose browser client did not compile: the seal moved into the crypto crate with a
dependency's default features on, those pull `getrandom`, and `getrandom` does not support `wasm32-unknown-unknown`. The
release workflow's jobs are linux, android and ios; the web job lived in ci.yml; nothing compared the two, so the release
page went out while the repo was red.

The web job is a workflow of its own now, called by ci.yml on every push and by release.yml. And `publish` checks the
results in its condition rather than only listing them under `needs`: it runs under `always()`, and a job that runs under
`always()` with a `needs` list runs whether or not those jobs passed. A gate that looks like one and is not is worse than
no gate, because it stops anyone from looking.

## A notice is marked told only once it is on screen

Both iOS notices - the unsealed-queue line and the other-device line - marked the account told before asking the screen to
show them. `warn` drops the alert when something is already presented (a permission prompt, another notice), so a device
opened at the wrong moment was marked told and never told: the one chance the line gets, spent on nothing. The failure is
silent by construction, which is why it survived until the drawing path was read line by line.

The rule: the thing that records "this person has been told" is called only with the answer to "was it actually shown".
`warn` returns that answer, and both notices mark told on `true`. The same shape is worth checking anywhere a marker is
written before the effect it stands for - the marker is what makes the effect happen exactly once, so writing it early
turns a retryable failure into a permanent silence.

The shared presentation path takes the title from its caller rather than imposing one: "another device" says what the
alert is about before the body is read, and sharing the guard must not cost that.

The other clients did not have this defect, and the reason is worth keeping: on Android the line is a piece of model state
(`notice`) that the screen draws whenever it is up, and on the desktop it is `queue_notice` drawn on the next frame, so
neither can lose it to a presentation conflict. iOS shows a one-shot alert, which is the only one of the three that can be
dropped - which is why the marker rule matters there and not there only.

## Read the project's own notes before forming a cause

A CI job ended "cancelled" with no steps, and the cause I gave it - its own 45-minute timeout - was wrong. The job's
annotation said "The job was not acquired by Runner of type hosted even after multiple attempts", and PROGRESS.md already
had a section called "Why the iOS job keeps being refused" that described exactly this, three refusals in an earlier
stretch, with the conclusion: it is contention for this account's single macOS allowance, and the answer is to ask again
at a different minute.

A note that exists and is not read is worse than no note, because it makes a written answer look unknowable. When a failure
looks familiar, the first search is this repository's own words - PROGRESS.md, docs/decisions.md, the workflow comments -
and only then the logs.

## The dot, the line, and the row say different things on purpose

Three defects in one afternoon all had the same shape: the app knew something was wrong and the screen said nothing, or
said something that argued with itself.

The first was the socket. A ping every 20 s with a 10 s deadline for the pong left the app saying online for **37.1 s**
after the link stopped answering, measured with a socket held open and its frames dropped - what a phone losing signal
looks like. The browser's own offline switch does not tear that socket down, so a first run using it said "never offline in
60 s" while the app was still genuinely connected: a bad test, not a finding. The timings are now 10 s and 5 s, and the
state has two stages. One silent probe says **reconnecting** and probes again at once; the second says offline and closes
the socket so the backoff can work. A link that answers the second probe goes back to online without ever having been
called offline, because a chat app that declares itself offline on a bad-but-alive connection is worse than one that takes
half a minute to notice.

The second was the row. A queued message was dim with no words on the web, said "sending" on Android, and said nothing at
all on iOS, while the dot beside it carried the only hint. All three now say **"waiting for the connection"** when the link
is not online. It is deliberately not Android's existing "waiting", which means a message blocked by a reason the person
can act on and carries a discard beside it: the two would be confused in the other direction. The queue drains by itself,
so this state has nothing to press.

The third was the sentence about the state fetch. Bounded at 30 s, a stalled `/api/state` first said "Can't reach the
server." - true of the request, but it sat under a green dot, and a person resolves that contradiction by trusting the
dot, which is the wrong one for a list that will not load. The line now says **"Messages aren't loading."** and the dot
stays the socket's truth. One sentence per thing that actually did not happen: `Api` still throws "Can't reach the
server." for a login or a key upload that failed, because that is what happened there.

Two rules come out of it. A bound belongs on every request that can hang, not on the one that was measured, because the
defect was never about which request it was. And when a message cannot be queued at all - the browser's storage refusing
the write - the app says so in words rather than in the browser's own name, and puts the text back in the composer: a
message that is nowhere must not look like one that is on its way.

## A fixture that can only make one state can only prove one picture

The queue-seal notice offers to open the chat holding the messages this device could not seal, and for two releases no
frame showed that offer being taken. The reason was in the fixture, not the app: it seeds the unsent row into chat
`900000000`, a chat the account does not have, because a row for a real chat is sent before anyone can photograph it - the
third run of the scene seeded chat 1 and the queue emptied it into the notes-to-self chat. That default is right for the
notice, whose state is a row that cannot go anywhere. It is wrong for the action, which only exists when the row is in a
chat the account has.

So the fixture takes `-seed-unsealed-queue-in <peer>` and looks the chat up by peer, refusing to seed at all when the account
has no chat with that name: a fixture that quietly fell back to the default chat would produce a green run and a picture of
the wrong state. The scene seeds into a chat whose peer has no device, which is the only chat that is both real and unable
to drain the row. Two frames, named apart - offered, and opened - because one of them alone leaves half the claim
unpictured, and the workflow fails by name when either is missing.

The rule underneath: when a picture is missing, read the fixture before the app. A fixture with one hard-coded state proves
that state and nothing near it.

## A grep on a built binary needs a positive control, and the file it reads is part of the proof

The iOS release check that the packaged app carries no test fixture was `strings "$app" | grep -q
'seed-unsealed-queue'`, one-sided. A grep that only ever fails to find something cannot tell "not
there" from "cannot see", so it is not a guard. Two things made it blind, and both were found by
running the other half of it:

- **A short literal is in no string table.** Swift stores a string literal of 15 UTF-8 bytes or fewer
  inline in the code as an immediate value, so `strings` cannot see it however much of the code was
  compiled in. `-seed-prep` was 10 bytes. It is `-seed-prep-fixture` now, and `SeededQueue.swift`
  says why the names are long.
- **Xcode 16 splits a debug app in two.** The executable is a stub; the code and its literals are in
  `kokogram.app/kokogram.debug.dylib`. The first run of the positive control grepped the stub and
  found nothing - the same blind guard, one layer down. The same split was hit independently in
  another tree the same night, which is as close to a second measurement of the same rule as this
  gets.

So both greps scan the whole `.app` bundle, not a chosen binary: a list of files is defeated by the
next dylib, framework or plugin, and on the release side a debug dylib that leaked into a shipped
bundle is exactly the file a grep of the executable would never look in. The Debug-side step runs
right after the build, before the UI tests, so it is proved on every run whatever the simulator does
with the tests; it prints the files it read and which one held each name.

## A failed UI test leaves the simulator signed in, and the next test's first assertion names the wrong test

The iOS UI tests share one simulator and one app. When BlockRowUITests failed partway through, it
left the app signed in with its session; the next test to run was FirstRunNoticeUITests, which
expects the sign-in form, and it failed at its first assertion - "no server field appeared" - for
the state the earlier failure left behind, not for anything wrong with it. A red that names the
wrong test costs a run and a wrong theory.

The scenes sign out themselves when they run cleanly (`signOutIfSignedIn`), so a green run keeps
the shared state honest; a red one cannot. Read the first test that failed before the ones after
it, and do not treat a later failure that is about the starting screen as a second finding.

## A search shows results, and nothing that has not been sent yet

SearchRowUITests found this: search a chat for a word and the row that does not hold the word is still on screen. The
core's search was not the fault - `cache.rs` `search` runs `msg_fts MATCH` scoped to the chat with `m.deleted=0`, and
`fts_query` quotes each word and prefixes the last, so a message without the word cannot match. The row came from the
thread's other source of rows: `reload()` read `pending = core.outbox(chatId:)` and the table counted
`messages.count + pending.count`, so a message the outbox had not delivered yet was drawn among the results whether or
not it held the words.

Decided: while a search is active the thread draws results only. Android's search is a list of results in its own sheet
(`Sheets.kt` `SearchSheet` draws `m.searchMessages(q)` and nothing else), and a result list that also shows a message the
search did not find says something untrue about the search. iOS keeps filtering the thread in place - the shape people
already have - and `drawnPending` is the one place that decides what else is drawn.

The frame and the trace now say which side a red is on: the scene writes `search-<stamp>.png` before its negative
assertion, and `reload()` writes `SEARCH q=<words> rows=<n> queued=<m>` so a row on screen is either counted as a result
or named as still queued.

## A search reads the history, so the scene that searches has to write the history first

The results-only rule above was right and the scene that found the fault was wrong, in a way worth keeping. A message
typed into the composer lives in the outbox until the server has taken it; `complete_outbox` is what removes the row and
puts the message in `messages`, and the search reads `messages`. The first version of SearchRowUITests typed both messages
and searched in the same second, so what it proved depended on whether the ack had landed. Run 53184724130 searched while
both were still queued, got nothing back, and failed at "the matching message is not in the results" - a true statement
about the history and a false one about the app. The run before it searched after one of the two had landed and failed at
the other assertion. Neither red was the app's.

So the scene writes its two messages from the other account's own core (`KokogramCore.open` in the test bundle, the same
device-of-its-own the text, receipt, block and safety scenes use). A message that arrived from the other account is in the
history by definition, so the search is asked in a state the app can answer.

Two things came out of it that are not about the scene:

- **A count that is zero by construction says nothing.** The trace first printed `queued=\(drawnPending.count)`, and
  `drawnPending` is empty exactly when a search is active - the line was designed to report the one number that could never
  be the answer. It prints `pending.count` now, the outbox itself.
- **The frame goes before the first assertion, not the second.** The red that mattered had no picture, because the frame
  sat between the two assertions. Both frames are now written before the assertions they belong to, and the workflow
  requires the app's own `SEARCH q=needle rows=1 queued=<n>` line beside them: a picture of a thread showing one message
  cannot tell a search that found it from a search that found nothing over an empty table.
