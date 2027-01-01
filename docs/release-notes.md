Kokogram 0.12.63 makes a refusal say what happened, and stops three writes that fired when nothing had changed.

What is new:

- A refused message now says why, in the same words on every client. iOS never handled the core's refusal at all: the row
  said "not sent, tap to try again", which is the same sentence for every refusal, and nothing anywhere said more. Android
  has shown the core's sentence since it was written. Both do now, and a scene on each client makes a real server refusal -
  the other account signs in on a device of its own and blocks this one - rather than seeding one.
- The sentence for a blocked send is the server's own, "you cannot message this person", because the block is met while the
  queue is fetching the peer's devices, before an envelope is sent. That path used to pass whatever the server said straight
  to a screen, so a database string or a bare "internal error" could have been the whole of what somebody read. The core now
  passes the two server sentences that are written for a person and turns everything else into "the server would not take
  this message", and the server's own text stays in the flush log where it already was.
- Three writes fired on every pass for a row that had not changed: `markTrying` and `markWaiting` in the web's queue, and
  `outbox_wait` in the core. Each writes only when something changed now, and each has a test that reads the change rather
  than the clock. It is the third appearance of the same fault, so it is written here as a pattern: every write in a flush
  loop is guarded on whether anything changed.
- A column only a new client understands is a downgrade path, so both sides have a test that runs the previous release's own
  statements against a file this build wrote. The core's quotes the previous release's insert and reads the row back as
  unknown; the web's quotes `v0.12.61:src/lib/queue.ts` the same way.

What was and was not run:

- Android: the refusal scene ran on an emulator and passed in run 53081025573. `refused-send.png` shows the message with
  "not sent, tap to try again" under it. The sentence itself was asserted from the screen and is not in the picture: the
  notice line is drawn outside every root this project's capture can reach, so no Android UI frame here can show a notice.
  That is a limitation of the frames, not of the app, and it is written down because every future scene that wants to prove
  what a notice says will meet it.
- iOS: the refusal scene ran on a simulator and passed in run 53081023428. `refused-server-8774136.png` is the chat with the
  refused message, the row saying "not sent, tap to try again", and the alert the app shows for a refusal: "not sent", "you
  cannot message this person", "ok". `refused-row-8774136.png` is the same chat after the alert is dismissed, with the row
  still saying it was not sent. The app records the refusal it received and the run is red without that line, which reads
  "REFUSED client=18f6878ce232fb58-0 sentence=you cannot message this person" - the sentence in the frame is the core's, not
  a string the test wrote.
- Web: the downgrade test and the queue guard run in the CI web job (27 files, 119 tests) with the browser suites.
- Not run: any physical iPhone, iPad or phone. Every frame here is from a simulator or an emulator.

Two notes for whoever reads the diff. A name or avatar row to someone who has not opened Kokogram on a device now waits with
a reason instead of failing and being deleted, and it is invisible to the screen because the pending list returns only
messages: a behaviour change nobody chose, recorded here rather than discovered later. And the Android frame transport reads
pictures out of logcat, a ring buffer that can lose chunks under load; it lost two in run 53081025573 and the frame gate
failed the run by name, which is the only reason it did not pass quietly.

Kokogram 0.12.62 says what a queued message actually is, on every client, and stops two of them guessing.

What is new:

- A queued message now carries whether this device recorded a preparation for it. Prepared means the sealed envelopes are in
  the file and the only thing left is the server's answer; unprepared means the queue went to prepare it and this file cannot
  say it was prepared; a row from a build that predates the column reports unknown, which draws exactly as it always did,
  because a migration that picked a side would be guessing with someone's messages. The reasoning is in the migration, where
  the next person will find it.
- The row for a message this device cannot confirm it prepared says so - "could not confirm it was prepared" - and offers a
  discard. Not "could not be prepared": the envelopes and the record are one write, so the only window left is a message that
  went out whose record write failed, and the words have to be true there too.
- The order of the sentences is the same everywhere, and each client has a test that walks it with two facts present at every
  step: a refusal, then a reason the core recorded, then this device's record, then the connection. A reason outranks the
  record because a reason means the core knows who the row waits for, so its promise is one the row can keep.
- The web's queue holds a message to someone who has not opened Kokogram on a device instead of failing it. It used to delete
  the row and say the message had failed; nothing had failed, and the other two clients keep the message and say who it waits
  for. The same sentence, in the same place, on all three.
- The web also keeps a message the server refuses. It used to delete the row and show a banner where the message had been -
  the one thing a messenger must not do. The row stays, says "not sent, tap to try again", and the words are the control.
- One set of sentences, pinned by equality on every client. iOS said "not sent, tap to try again" while Android said "not sent
  - tap to try again", and the iOS test checked a prefix and a verb, so it passed on both. Both suites now pin the strings, and
  the web's live in one module with the same test.

What was and was not run:

- iOS: the scene ran on a simulator and passed (run 53068113657). The frames: the row saying it could not confirm a
  preparation with the waiting row beside it, the same chat after the swipe's discard, the row from an older file still saying
  "sending", and that row after a swipe that offered nothing. The app's own record backs the last two: "SWIPE
  client=seeded-fixture state=sending discard=no" and "SWIPE client=seeded-fixture state=could not confirm it was prepared
  discard=yes". A refused swipe leaves the screen exactly as it was, so the picture alone could not show the gesture arrived;
  the record is what proves it.
- Android: the scene ran on an emulator and passed (run 53069793607), with frames of the row and of the row gone. The state is
  written into the app's own cache database, and the emulator's network is taken away through the instrumentation's shell first,
  because an online queue retries a row it could not prepare and the retry records a reason, which outranks this state.
- Web: the scene ran in a browser here and produced five frames - the waiting row, the row this store cannot confirm, that row
  gone, a refused message with its words still on screen, and the same row after the retry, back in the queue waiting for a
  peer who has no device. The frames are taken at 780, the narrowest column the desktop layout produces, because that is where
  the state line and its control have to hold together.
- The unknown state is photographed on iOS only. Online, Android and the web send such a row within the same tick, and offline
  it reads "waiting for the connection", which is a different true sentence; building machinery whose only job is to hold a
  state that is meant to vanish would be scaffolding outliving its subject. It is asserted on both instead.
- Not run: any physical iPhone, iPad or phone. Every frame here is from a simulator or an emulator.

Two notes for whoever reads the diff. The Kotlin bindings are edited by hand in the shape the generated file uses, because
regenerating them here rewrites 869 unrelated lines: the committed file was produced by an older uniffi than the tree pins.
And the web's queue now has three outcomes beside sent - waiting, refused, and unprepared - where it had two.
Kokogram 0.12.61 finishes the queue-seal notice: it offers the chat holding the messages this device could not seal, and a
drag now puts the keyboard away.

What is new:

- The queue-seal notice offers to open the chat holding the unsent messages when they are all in one chat. The notice
  already told a person to send or discard them and gave no way to do either, which is a warning that gets dismissed. With
  the unsent messages in more than one chat it keeps only its dismissal rather than guessing which chat was meant.
- The chat dismisses the keyboard as soon as the message list is dragged. It was set to dismiss interactively, which only
  follows a drag the table reads as a dismissal: two scene frames came back with the keyboard still covering a third of the
  picture, and the row the frame was for was squeezed above it.
- The scene can build the state the offer exists for. The queue fixture used to seed its row into a chat the account does
  not have, which is what keeps the row queued and also why the notice could not offer to open it. It now takes the peer's
  name and looks the chat up, seeds into that chat, and refuses to seed at all when the account has no chat with that peer
  rather than quietly falling back to the chat it does not have.
- A seed argument the fixture does not recognise is a failure with its name printed, not a launch that did not ask for the
  fixture. The first version matched one argument name and treated every other launch as "not asked", so a scene seeded
  nothing, the app was right to stay silent, and the test failed three steps later with no seed line anywhere. The workflow
  now fails the run by name on any SEED line that is not "SEED ok:", which covers the unknown argument, a chat the account
  does not have, and a statement the database refused.

What was and was not run:

- The scene ran on a simulator and passed in one run (ios run 53053962778): five tests, including the new one that asserts
  the notice carries "open chat", takes it, and asserts the chat that opens is that peer's.
- The frames from that run: the notice over the chat list with "later" and "open chat" beside it; the chat with the peer who
  has no device after tapping it; the waiting row and the same words after the row went, both without a keyboard; and the
  first-run notice pair.
- The run's own seed file backs the pictures: three "SEED ok: 1 queued row(s) hold their text in the clear" lines, one per
  seeded launch, and "QUEUE-CHECK sealed=false unsealed_rows=1" for each account whose notice was photographed.
- The scene ran again on the tree this release carries, with the fixture guard in the path (ios run 53056232038): green, the
  same seven frames, the same three "SEED ok:" lines and no other SEED line, so the guard stayed quiet on good seeds.
- Both frames here are a DEBUG build with a seeded fixture, and the names of those frames say so. The keyboard-free pair is
  from an account with a real chat and a real message to someone who has no device; the queue notices are from the fixture.
- Not run: any physical iPhone or iPad. Every iOS frame here is from a simulator.

One defect this release found and does not fix. In the picture of the chat the notice opens, the seeded row reads "sending"
while the row beside it says what it is waiting for and when it will go. The label comes from the core reporting either a
refusal or a reason, and a row whose own write is refused reports neither, so it can sit at "sending" for ever and cannot be
discarded - the same state the notice is about, on a device whose disk will not take the write. That is the next batch's
work, not this release's, and it is written here rather than left for someone to find in a frame.
Kokogram 0.12.60 builds the iOS app for release again, stops telling a brand-new account that its queue could not be
sealed, and closes the hole that let 0.12.59 publish without an IPA.

What is new:

- The app compiles in the Release configuration again. 0.12.59's tree read a debug-only symbol outside its `#if`, so the
  packaged iOS app could not be built from it: that release published the desktop, Android and flatpak files and no IPA.
  The fix is one line, and the mistake was mine.
- The tests job compiles the app in the Release configuration on every push, for the simulator. The tests build Debug,
  which is why every push was green while the release build was broken; the flag that matters is the configuration, and it
  is now exercised before a tag rather than by a tag.
- A brand-new account is no longer told its queue could not be sealed. Signing up empties the store, including the record
  that says the queue is sealed, and nothing wrote it back until the next launch - so the first thing a new account saw on
  its chat list was a warning about messages it had never queued. That is the kind of defect a person meets on their first
  launch and assumes is their own fault. The record is written back when the store is emptied, which is the same rule the
  app follows when it opens the file.
- The queue-seal notice offers to open the chat holding the messages this device could not seal, when they are all in one
  chat: a warning that names the cure and gives no way to take it gets dismissed. With the unsent messages in more than one
  chat it keeps only its dismissal rather than guessing which chat was meant.
- The release page no longer carries a reason for a missing IPA written by a job that could not know it. 0.12.59's page said
  the macOS runner was not available when the truth was that the app did not compile; the sentence is written by the job
  that knows the packaged-app job's outcome, and it asks the release's own asset list first.

What was and was not run:

- The iOS scene ran on a simulator and its four tests passed in one run (ios run 53047412575, waiting-row job 22:19:09 to
  22:29:23): the first-run notice, the queue notice and its sealed-queue half, and the waiting row.
- The state behind the notices was built, not staged, and the run says so itself: "SEED ok: 1 queued row(s) hold their text
  in the clear", "QUEUE-CHECK sealed=false unsealed_rows=1", "QUEUE-SHOWN shown=true", "CLEAR done" when each fixture was
  taken down again.
- The frames from that run: the permission dialog over the chat list, which proves the dialog was up and says nothing
  about what is behind it; the same notice alone once the dialog was answered, on an account that was seeded with one
  unsent message and relaunched, where the notice is the right thing to show; the queue-seal notice on a separate seeded
  account; the waiting row under a message to someone with no device; and that message stored with the row gone once the
  other device opened the app.
- A notice that is absent cannot be photographed, so the fix for the brand-new account is proved by an assertion rather
  than by a picture: the queue-notice test fails if any notice is on screen during the sign-up launch. That assertion was
  red on the bug on the run before this one, which is how the bug was found, and it is green here.
- Two limits stated plainly. The waiting-row frame still has the keyboard in it: the scene drags the list to dismiss it and
  the dismissal did not take with the app's `.interactive` setting, so the frame is what it is. And the notice frame shows
  only "later": the open-chat action appears when the unsent messages are in a chat the account has, and the fixture's row
  is deliberately in a chat it does not, which is what keeps the queue from sending it. Both are the next release's work.
- The Release compile is proven by the tests job of every push since 88616f6, and by this release's own IPA.
- Web, Android and desktop are unchanged since 0.12.59 and their suites passed on this tree.
- Not run: any physical iPhone or iPad. Every iOS frame here is from a simulator.

0.12.59 published without an IPA. That tag is not moved and its page carries the reason; this release carries the fix.

Kokogram 0.12.59 says what a queued message is waiting for, on every client, and fixes the iOS app opening on a
sign-in form it did not need.

What is new:

- A message that has not gone out yet says why, in one sentence on all four clients: "waiting - this will go when <name>
  opens Kokogram on a device" while the other person has no device to receive it, and "waiting for the connection" when
  this device has no link. Before this, the row was unexplained on Android, iOS and the desktop, and the web said
  something different.
- The connection has two stages: the first missed check says reconnecting, the second says offline. A link being
  rechecked is no longer reported as this device being offline - not on the dot, not in its accessible name, and not in
  the profile line, which says the presence cannot be checked while the link is being rechecked.
- The web's state line names the request rather than the server: "Messages aren't loading." when the list could not be
  fetched, while the dot still tells the connection's own story. A fetch that never answers is bounded at 30 seconds
  instead of leaving the old list on screen for ever.
- The browser says when it could not save a message - "This browser could not save the message, so it was not sent." -
  and the words stay in the composer.
- On iOS, a launch that already holds a session opens on the chats. Until now the app opened on the sign-in form every
  time, holding a session it never looked at, which also meant a device's queued messages only moved after someone typed
  their password.
- On iOS, the queue-seal and other-device notices are marked told only once they are on screen, and each keeps its own
  title. A notice marked told when it had only been asked for spent an account's one chance at it on an alert nobody saw.

What was and was not run:

- The iOS scene ran on a simulator and produced its first frames: the waiting row under a message to someone with no
  device, the same message stored with the row gone once that device opened the app, and the queue-seal notice on the chat
  list. All three tests passed - ios run 53035284866, waiting-row job, 20:46:14 to 20:57:22.
- The state behind that notice was built rather than staged, and the run says so in its own file: "SEED ok: 1 queued
  row(s) hold their text in the clear", "QUEUE-CHECK sealed=false unsealed_rows=1 account=qn8750361 already_told=false",
  "QUEUE-SHOWN shown=true". The job now fails by name if the unsealed row is not there, so a green scene means the
  fixture built the state it photographed.
- That run's conclusion reads failure, and the failure is not the scene: the tests job in the same run was never acquired
  by a runner - the capacity refusal this repository has hit all day, with no steps run - and the verdict job reports it.
  The waiting-row job itself passed.
- Web: the unit suite and the real-browser suites against a real server passed on this tree (ci run 53012961327),
  including a slow-link run that prints the states it went through: online -> reconnecting -> offline -> connecting ->
  online, at 13 s, 17 s and 18 s.
- Android: the build and the unit tests run on every push and passed (ci 53012961327, android-tests).
- Desktop: cargo test -p kokogram-ui passed (53 tests) and the workspace suite passed.
- Not run: any physical iPhone or iPad. Every iOS frame in this release is from a simulator. The walk that photographs
  the queue-seal notice behind the notification permission dialog is on main and has not run yet; it is not part of this
  release's evidence.

Kokogram 0.12.58 tells a person when the part of the browser app that encrypts their messages did not load.

What is new:

- If the encryption module does not load - a dropped connection, a proxy that mangles it, a stale cached file - the web
  app used to leave the sign-in form up and then put "Cannot read properties of null" in the box where the password goes
  when the button was pressed. It now says what happened and what to do: "Kokogram could not load the part of itself that
  encrypts your messages, so it cannot sign you in yet. Reload the page; if it keeps happening, check your connection."
  Recovering an account without the module says the same thing.
- 0.12.57 carried the browser's sealed queue and the queue-seal line; this release only adds the sentence above.

What was and was not run:

- The state was produced rather than staged: the crypto module's own request was blocked in a real browser against the
  built site, which is what a failed load is, and the frame shows the sign-in form saying that sentence where the
  password field is.
- The browser suites (unit, and the real-browser ones against the real server) run on every push and passed for this.
- Not run: iOS on a phone; the iOS queue-seal line is still not claimed, because its seeded run is not green.

Kokogram 0.12.57 seals the queue in the browser too, and closes the sentence 0.12.56 had to write about the web.

What is new:

- On the web, a message that has not gone out yet is now stored sealed, with the same construction the desktop, Android and
  iOS apps use: the same key derivation, the same cipher, the same format. It is not a second implementation - the
  construction lives in the Rust crypto crate and the browser calls it, so a row written by one client opens in another.
- A queue written by an earlier build is sealed the first time the app opens, and a row that cannot be read stays as it is
  rather than being thrown away.
- The web client says the queue-seal line too, once per account, in the same words as the other clients: when it cannot
  confirm the messages it has not sent are sealed, and nothing at all when it can. The answer is the core's answer: the
  record written when a scan found nothing in the clear is still there, and a scan taken now still finds nothing.
- 0.12.56's page said that on the web, queued messages are stored as you typed them and the app cannot tell you that. That
  is no longer true, and this is the release that changed it.

What was and was not run:

- The web change is proven by its tests rather than by a picture: the unit suite (107 tests) includes one that reads the
  browser's store back and asserts the plaintext is not in it - it fails if the sealing is removed - one that counts the
  writes for a queued row (the row is written once, and a later pass may only record the envelopes it is waiting to send),
  and one that asserts an envelope can never be the row's sealed body. The real-browser suites against the real server run
  on every push and passed for this change.
- Not photographed: the queue-seal line on the web. The state it is about - a store that holds text in the clear and will
  not take the rewrite - cannot be produced truthfully in a browser yet: the web store seals as it writes, and a seal that
  fails throws rather than storing the words. A frame would have to fake the failure, so there is no frame.
- The desktop line was photographed on the published 0.12.56 AppImage, and the state behind it is built rather than
  asserted: a queued row written the way an older build wrote it, plus a trigger that refuses the rewrite.
- iOS: still not claimed. Its seeded run is not green yet, so nothing here says the line is drawn on an iPhone.
- No release is cut from a tree whose browser client does not build any more: the release workflow now runs the web
  workflow and refuses to publish unless it passed. 0.12.56 was published from a tree whose web build was broken - nothing
  broken shipped, because a release has no web artifact, but the repo was red while its page said nothing about it.

Kokogram 0.12.56 says so when a device cannot seal the messages it has not sent yet, and stays quiet when it can.

What is new:

- A device whose queue it cannot seal now says so, once per account, in the words every client uses: "Kokogram could not
  seal the messages this device has not sent yet, so they are readable in its files. Sending or discarding them and
  opening the app again clears this." The line appears only in that state. It does not tell the person to open a newer
  version, because the person it is about has already done that; it says what is true and what clears it.
- The answer comes from the core, from the database file itself rather than from the build's own assumption: if any
  queued row still holds its text in the clear, the queue is not sealed. A queue that is sealed says nothing at all, and
  that silence is what keeps the line meaningful when it appears.
- The Android app on main carried a Kotlin binding generated from a build with a feature the Android build never uses, so
  its interface checksums did not match the library in the apk and it died in `onCreate` before a single test ran. No
  released build had it; it is fixed, and the emulator run that used to die before its tests now runs them.
- The queue's seal construction (the key derivation, the cipher, the nonce length and the format) moved into the crypto
  crate, where the browser will be able to use the same code rather than a second copy of it. The values a build before
  the move produced are pinned in both crates, and the row sealed by the old build still opens with the new code.

What was and was not run:

- Desktop: the line is photographed on a release build of this commit, with the state built rather than assumed - a
  queued message written the way an older build wrote it, and a disk that refuses the rewrite, which is exactly what a
  device that came from an older build can be left with. The frame shows the line above the chats, dismissible, the same
  shape as the new-device line beside it.
- Android: an instrumented test builds the same state in the app's own database file and signs in through the app's own
  path, and asserts the app decides to say the words. It passes on the emulator. It does not photograph the bar; the bar
  is the one the other notices use.
- iOS: not proven in this release. The state is seeded by a debug-only launch argument and a UI test drives the app's own
  screens on a simulator, but the run is not green: the line did not appear in the seeded state, and the fixture left a
  trigger in the app's database that broke the next test in the same run. Until that run is green, this release makes no
  claim about the iOS app; the line is in its code and is not shown to be drawn.
- Not run: iOS on a phone. Not proven yet: that a release build of the iOS app does not contain the fixture's launch
  argument - the check for that runs at the next release and has not run.
- On the web, queued messages are stored as you typed them, and the app cannot tell you that - it has no way to seal them
  there yet. That is the next piece of this work, not a claim this release makes.

Kokogram 0.12.55 makes a message that is waiting for someone actually go when that person opens the app.

What is new:

- 0.12.54 drew a message to someone who had never opened Kokogram on a device as a quiet row saying "this will go when
  <name> opens Kokogram on a device", and it did not go. The clients look again when the server tells them something
  changed, and the server told them about chats, groups, blocks and settings but never about a device appearing. A device
  publishing its keys now tells the people who share a chat with that person, so the sentence is true on every client: the
  row goes by itself, with nothing pressed, the moment they sign in somewhere.
- On Android the row also failed to redraw when that reason arrived: the app updated its pending list when the queue
  changed, and the row read its reason through a different piece of state, so a row already on screen kept saying
  "sending" after the core had decided there was nobody to send to. It redraws now.
- A note on 0.12.54's seal, which its own page can be read as overstating: a queue written by an earlier build stays
  exactly as it was until the app is opened on that device. Updating alone does not re-seal it, and the text of an unsent
  message stays readable in the old file until the first launch after the update. The re-seal happens at that launch.

What was and was not run:

- The event is photographed on a phone rather than argued. On the Android emulator the row says "waiting" with "discard"
  beside it and "this will go when <name> opens Kokogram on a device" under it, and a second frame shows the same words as
  a message in the chat after the other account signed in on a device of its own. That run is green: 13 of 13
  instrumented tests, every frame taken.
- On iOS the same scene drives the app's own screens on a simulator - the sign-in form, the recovery gate, the chat list,
  the composer - and the run is green with both frames: the row waiting, and the row gone after the test signed the second
  account in from inside itself.
- Every frame names its own run: the message text, the sentence and the picture's file name carry one clock stamp, so two
  runs cannot produce the same picture and nobody has to say which run one came from.
- The server has a route test for the notification and its audience: a device publishing its keys tells everyone who
  shares a chat with that user, and does not tell someone who shares none. Removing the notification makes the first test
  fail, which is how it is known to guard anything. 106 server tests pass.
- Not run: iOS on a phone. iOS sign-in and the waiting row are driven on a simulator, not on a device.
- No follow feature exists in any client, so an accepted follow against a live server has still not been tried.

Kokogram 0.12.54 does not leave the text of an unsent message in the clear on the disk, and says who a message is
waiting for.

What is new:

- The queue is not encrypted - it is now. A message waiting to be sent is stored on the device sealed with a key derived
  from the same key that protects the app's encryption state, so a copied database file no longer opens the text of
  anything that has not gone out. A queue written by an earlier build is read as it was, re-sealed the first time the app
  opens, and the file is compacted at that moment so the plaintext does not survive in its free pages. This was the one
  place a message was readable at rest, and docs/crypto.md says so in the threat model; docs/decisions.md records the
  options and why this one was taken.
- The database file is created readable only by its owner, and an existing one is corrected when it opens.
- A message to someone who has not opened Kokogram on a device yet used to be drawn as a failure: "not sent" with a retry
  that could not work. It is a wait now. The row says "waiting" in the quiet colour with the sentence "this will go when
  <name> opens Kokogram on a device", offers nothing to press, and can be discarded. It goes by itself the moment that
  person's device appears, because a state change from the server now kicks the queue.

What was and was not run:

- The seal is proved by the negative test: a message queued, the database read back as bytes, the text absent, and the
  message still there and identical when the database is opened again with the key. The migration is proved by a database
  written the way the old build wrote it, which keeps its queued message and no longer holds the text afterwards - and that
  test was made to fail by disabling the compaction, which is how it is known to guard anything.
- The waiting row is photographed on the desktop, and the same state is on Android and iOS with the same sentence. The
  desktop is the only client where the wait ending by itself is shown on a frame; on Android and iOS it is proved in code
  and unit tests, and the nightly sweep is where those frames will come from.
- Not run: iOS on a phone. Not run: iOS sign-in anywhere. No follow feature exists in any client.

Kokogram 0.12.53 says a message the server refused in the app's own words, not the server's.

What is new:

- 0.12.52 drew a refused message as a message that did not go: the words on their own line, "not sent" and "try again"
  under them, one copy of the message, and the reason above the field where the typing happens. The reason was still
  whatever the server had said, pasted into "Message not sent: ..." - and a database rejection would have put a SQLite
  constraint name on the screen.
- The banner now says what happened in words the app owns: "the server would not take this message", "you cannot send to
  this chat", "this chat is gone", "the server could not store the message", and for a message too large to send to every
  device, that. Anything the app does not recognise gets the plain sentence. The server's own text stays in the log.
- The mapping is in the core, so every client inherits it: the same refusal reads the same way on the desktop, on Android
  and on iOS instead of each client inventing a sentence.

What was and was not run:

- Pinned by a test that hands an unrecognised code a made-up server error and checks that neither the code nor the text
  reaches what a person would see. Core unit tests 66 pass.
- Photographed on released assets, each naming its own build in the message it sends: 0.12.51 draws the refused message
  as a row saying "sending" with the words still in the field, and 0.12.53 draws it as "not sent" with "try again" under
  it, the field empty, and the banner in the app's words.
- Not run: iOS on a phone. Not run: iOS sign-in anywhere. No follow feature exists in any client, so an accepted follow
  against a live server has not been tried.

Kokogram 0.12.52 draws a message the server refused as a message that did not go, and keeps one copy of it.

What is new:

- 0.12.51 drew a refused message as an ordinary row: it sat in the chat looking like a message that went. It says so now.
  The message is on its own line, "not sent" is under it in the same column, and "try again" sits beside the reason. The
  message body holds what the person typed and nothing else.
- The row is the only place a refused message lives. The words used to be put back in the composer as well, so the same
  unsent message existed twice on screen and the two copies could disagree the moment either was edited; a stray Enter
  then sent it twice. The field now stays empty and the reason - "Message not sent: the server refused this message" -
  sits where the typing happens and stays until it is dismissed. Pressing "try again" puts the row back in the queue, and
  the sentence goes when the message does.
- Android and iOS keep "not sent, tap to try again", because there the row itself is the control and the sentence
  describes it. The claim they share with the desktop is "not sent".

What was and was not run:

- Photographed end to end on a build of this tree: the row refused, a retry that was refused again with the row still
  there and still saying so, and a retry after the server returned that became a stored message with a time. The core's
  own log for that run: "send rejected id=... code=invalid message=the server refused this message" twice, then
  "complete step=stored".
- The before frame is the released 0.12.51 AppImage, where the same refused message is drawn as an ordinary row. The
  after frame on the released 0.12.52 asset is taken once this publishes and is reported with it.
- Desktop tests 51 pass.
- Not run: iOS on a phone. Not run: iOS sign-in anywhere. No follow feature exists in any client, so an accepted follow
  against a live server has not been tried.

Kokogram 0.12.51 says a deleted message is deleted in the chat list, draws the messages iOS is still holding, and stops iOS
eating the words when a send is refused.

What is new:

- The chat list preview used to disagree with the row above it: a chat whose last message was deleted showed "message
  deleted" in the conversation and either the same words or, on the web, nothing at all in the list - even while the delete
  was still waiting to go out. All four clients now say the same thing in both places: "message deleted" once it has gone,
  "message deleted, still going out" while the queue still holds it.
- iOS draws the messages it is still holding. A message that had not gone out used to leave the composer and appear
  nowhere until it sent; it is a row of its own now, saying "sending" while it is on its way and "not sent, tap to try
  again" when the server refused it, with a tap to put it back in the queue. The same words Android uses.
- iOS clears the composer only once the core has taken the words. A send or an edit the core refused - text past the
  length limit, an outbox that cannot store the row - used to clear the field first and swallow the reason, so the message
  was gone with nothing said. The words now stay where the person can try again.
- The iOS tests run on every push to main, and the verdict job was changed with them: left alone it would have called the
  tests "not due" on a main push and passed a failing test job. Twenty iOS tests now, five of them new.

What was and was not run:

- Proved by breaking each new rule on purpose and watching its test go red, then reverting: the core's pending-delete
  tests, the five iOS tests (two mutation passes on a pull request, so main never carried a break), the Android preview and
  deleted-row tests, and the desktop's composer rule. The iOS run that carries all of them is green on main.
- The chat list preview is photographed on the desktop, before and after, on the released binaries: 0.12.50 shows the row
  saying "message deleted  still going out" while the list under it says only "message deleted"; 0.12.51 shows both.
- Not run: iOS on a phone. The app builds for the simulator and its tests run there, but nobody has installed this build
  on a device, so nothing here says how it behaves in someone's hand. iOS sign-in against a live server is likewise
  unproven from this side. There is no follow feature in Kokogram's server or clients, so there is no accepted follow to
  prove.

Kokogram 0.12.50 shows a delete that has not gone out yet, on every client, and stops applying a change it could not queue.

What is new:

- A message deleted while the server is unreachable used to read as simply gone, on every client, while the other devices
  still showed it. The delete is durable - it waits in the outbox and lands when the connection is back - so the row now
  says so: "message deleted" with "still going out" beside it, the same sentence on the web, the desktop, Android and iOS.
  The line comes from the queue itself and goes when the queue drains, not on a timer.
- The core applied a delete or an edit locally and then threw away the queue's answer, so a queue that could not store the
  row - a full disk, a corrupt database - left the message deleted or edited on this screen and never sent anywhere, with
  nothing said. Both now queue first and apply only after the queue took the row, so that failure comes back as an error
  the client already shows ("that message was not deleted: <reason>") and the message stays where it was.
- iOS said "(deleted)" where the other three said "message deleted". One sentence now.

What was and was not run:

- Proven on the desktop, driven twice by the same script with one binary difference. Before, on the released 0.12.49
  AppImage (sha256 6c3a4653...e4ed, checked against that release's SHA256SUMS in the run's own output): send a note in the
  self chat, kill the server, delete it - the row reads "message deleted" and nothing else. After, on this tree's build:
  the same steps, the row reads "message deleted  still going out".
- A test that goes red against the old code: with the outbox taken away, a delete must come back as an error with the
  message still there. Run against the 0.12.49 tree it fails on "a delete that cannot be queued is not a delete"; on this
  tree it passes. The Rust workspace suite passes (20 suites), the desktop's 49 and the Android unit suite's 111 with one
  skipped, and both the Android and the iOS jobs compiled this tree on CI.
- Not proved, and not claimed: the queue draining while the row is on screen is not driven on any client - only the stuck
  case is photographed. There is no Android device frame for the queued state: the instrumented flow deletes against the
  server the CI job starts on the host, and a test cannot stop a server it does not own, so the Android evidence is the
  render harness's two rows rather than a phone. And on iOS a delete that fails is still swallowed - the call is written
  as `try?`, and that screen has no notice surface to show a reason in; it is the next item, written down rather than
  guessed at.

Kokogram 0.12.49 stops the web client answering for asks that failed, in five more places.

What is new:

- Linked devices says the same sentence on both clients now: "could not ask the server which devices are linked: <reason>"
  and "asking the server which devices are linked". The desktop had that wording first; the web had drifted to "which
  devices this account has".
- The Recovery phrase section dropped the failure of its read, so a browser that could not read its own store fell
  through to "This browser does not hold your recovery phrase" - a claim made without reading anything. It draws one of
  three states now: the phrase, or "could not read the recovery phrase this browser holds: <reason>" with "try again", or
  "reading the recovery phrase this browser holds".
- The screen that asks you to save your phrase after signing up had the same dropped failure, and worse: with no phrase
  and no explanation it left Continue disabled, so the person was stuck on a screen with no way forward. It says what
  failed and offers "try again".
- Safety numbers said "No keys to compare yet" whenever it had nothing to show, including when the read failed - on the
  one surface someone opens to check a contact. Three states now. The wording is about this browser, not the server,
  because the numbers come from this browser's own pins; the first version of that line said "ask the server", and reading
  `engine.safetyNumbers` is what caught it.
- Search said "Nothing matches" when the search itself had failed. It says the messages on this device could not be read.
- Pin, mute, archive and restore were fire-and-forget: pressing "Archive chat" offline closed the menu with nothing
  changed and nothing said. They report the failure through the notice now, and that notice has no timer - a failure stays
  until it is dismissed, because a line that vanishes after four seconds leaves the person believing it happened.

What was and was not run:

- Proven in Chrome against the built client, with the server killed and the page reloaded so the calls really fail: the
  archive notice reading "that chat was not archived: Can't reach the server." with the chat still in the list and
  "offline" in the corner (/tmp/desk-web49-2-archive-failed.png). The devices and search states proved in 0.12.48 are
  unchanged in shape.
- `npm run check` reports 0 errors and 0 warnings, and the web suite passes: 22 files, 93 tests.
- Guards, not proofs, and named as such: the safety-number line and the two recovery-phrase lines report failures of a
  read from this browser's own store, which the drive could not provoke - the safety panel opened and correctly said "No
  keys to compare yet" for an account with no pins, which is the true answer rather than the failure branch. The push
  control's line from 0.12.48 is in the same position.
- The chat surfaces outside Settings - message actions, the profile panel, the group panel's own asks - have not had this
  survey yet, and are not claimed to be done.
- iOS and Android are unchanged in this version.

Kokogram 0.12.48 stops the web Settings screen from answering questions it could not ask.

What is new:

- The Devices section used to fill itself from a request whose failure was dropped. A browser that could not reach the
  server drew an empty list under the sentence about keys - the screen saying this account has one device, which it had
  never asked. It draws one of three states now: the devices, "could not ask the server which devices this account has:
  <reason>" with "try again", or "asking the server which devices this account has" while the ask is out.
- The push control had the same shape, and gets the same three states with "could not ask this browser whether alerts are
  on: <reason>" and "try again".
- Both panels that look people up - the new-chat panel and "add someone" in a group - dropped their failures too, so an
  unreachable server read as "No users match", and the hits from the last successful search stayed on screen for Enter to
  act on. The failure is a line now, in the place the results would have been, with "try again"; the stale hits are
  cleared, so nothing can be acted on that the screen has not just found.

What was and was not run:

- Proven in Chrome against the built client at 6663cd5, with the server killed and the page reloaded so the asks really
  fail: the Devices section reading "could not ask the server which devices this account has: Can't reach the server."
  with "try again" and no device list under it (/tmp/desk-web48-3-devices-failed.png), and the New chat panel with a name
  typed reading "could not look up people: Can't reach the server." with "try again" and no "No users match."
  (/tmp/desk-web48-4-search-failed.png). With the server answering, the same section lists the device with its last
  active date.
- `npm run check` reports 0 errors and 0 warnings, and the web suite passes: 22 files, 93 tests.
- The push control's failed-ask state is a guard, not a proof: `pushEnabled()` asks the browser rather than the server and
  answers false in an ordinary browser, so the line appears only when the platform itself rejects. Two attempts to make it
  reject in the drive (a service worker registry that never becomes ready, a `getSubscription` that throws) did not
  reproduce it, and the frame therefore shows the ordinary "Turn on" with nothing claimed about it.
- The group member count was checked as a neighbouring case and is not stale: it reads from the chat object, which the
  add and remove calls refresh.
- Where the web Settings work stands: the privacy switches shipped in 0.12.45, these three places are fixed here, and the
  screen is not claimed to be finished - the sections that ask the server are the ones that needed this treatment, and
  this is the list of the ones found so far.
- iOS and Android are unchanged in this version.

Kokogram 0.12.47 photographs the pin switch, and gives the iPhone the privacy switches.

What is new:

- iOS Settings has a Privacy section: "Show when I am online", "Send read receipts" and "Send typing indicators", with the
  same sentences as the desktop, the web client and Android. "asking the server which settings this account has" while the
  ask is out; "could not ask the server which settings this account has: <reason>" with "try again" when it fails; and a
  save the account refused moves the switch back and says "these settings did not change: <reason>". iOS was obeying the
  account all along - the gate is in the core, which refuses receipts and typing unless the account allows them - so what
  the phone lacked was a way to see and change the values, not obedience to them.
- The emulator job produces every picture it claims. The pin test's picture could never be pulled off the device: the suite
  runs under AndroidX Test Orchestrator with a clean app per test, so the file it wrote was deleted by a later test. The
  test already streams the same bytes through logcat, and the job now rebuilds the picture from there.
- A required frame that is missing fails the run, and says which one: "these frames were not taken: <names>".

What was and was not run:

- The pin frame, from run 52805256972, and the job's own record of it, verbatim, both lines about the same picture:
  "frame pin-sheet.png not taken (not a PNG: cat: files/pin-sheet.png: No such file or directory)" and
  "frame pin-sheet.png taken (103359 bytes, rebuilt from logcat)". The file really was not on the device and the picture
  really exists; the second line says where it came from. It shows the chat options sheet with "pinned" on, "muted" and
  "archived" off, and the test's own log line in the same run reads "wrote pin-sheet.png, 100149 bytes, roots=1".
- The guard, in the same breath: run 52802509999 failed on "these frames were not taken: pin-sheet.png" because the
  rebuild was calling the reassembler at a path it does not live at. The guard turned my bug into a red run instead of a
  green run with no picture. The reassembler was also proven locally in both directions before any run: a whole picture
  reassembles byte-identically from brief, threadtime and raw logcat, and a lost chunk fails with "missing chunks: [0]"
  and writes no file.
- The privacy card's two states, from the same green run 52805256972: the account's own values with no failure line, and
  with the server stopped, "could not ask the server which settings this account has: ... Connection refused (os error
  111)" with "try again". Both are emulator frames from commit 5adfe2e's tree, not from the published APK.
- iOS compiles: the compile job on the commit is green (run 52803755649). No frame of the iOS switches exists - there is no
  macOS and no simulator on the machine these notes were written on - and no device test drives them.
- The desktop and web clients are unchanged since 0.12.45.

Kokogram 0.12.46 draws the privacy switches on Android, and stops a sign-in from being lost.

What is new:

- Android's Settings has the Privacy group now, with the same three switches and the same sentences as the desktop and
  the web client: the account's own values once it answers, "could not ask the server which settings this account has:
  <reason>" with "try again" when the ask fails, and a save that did not take puts the switch back and says so. The
  switches decide what this device sends, and they start off until the account has answered.
- A session written at sign-in could be lost. The token was saved with an asynchronous write, so an app that was killed
  or crashed a moment after signing in opened on a login screen with nothing to explain it. The write is synchronous now,
  for the token and for signing out.
- The emulator job takes the pictures its tests take. It had a step that pulled them after the emulator had already been
  killed, so in four runs it produced no file at all and uploaded no artifact; the pull happens inside the run now, and a
  frame that is missing is named as missing, with the reason, instead of leaving an empty artifact behind.

What was and was not run:

- The device suite on the emulator: 12 tests, all passing, including PrivacyOnlineDeviceTest.theSwitchesShowWhatTheAccountHas
  and both PinScreenTest tests; then the offline half, 1 test, passing, after the job confirmed /healthz was down. Two of
  those pin tests had failed in an earlier run of the same app code because a system "Pixel Launcher isn't responding"
  dialog held the window's focus on the job's two-core emulator - the box, not the app.
- Frames from run 52779707422 at commit c7025f5, an emulator build rather than the published APK: the online card reads
  On, On, Off for presence, receipts and typing, with no failure line; the offline card reads "could not ask the server
  which settings this account has: http://10.0.2.2:18090/api/settings: Connection Failed: Connect error: Connection
  refused (os error 111)" with "try again". The offline frame shows two of the three switches reading off; the refusal
  sentence and the button push the third below the bottom of the picture.
- What the job itself recorded, verbatim, including the frame it did not get:
  "frame pin-sheet.png not taken (not a PNG: cat: files/pin-sheet.png: No such file or directory)".
- iOS still does not draw these switches.

Kokogram 0.12.45 gives the web client the privacy switches, with the desktop's three states and sentences.

What is new:

- The web client had no privacy settings at all: the account could say you do not send read receipts or typing indicators,
  and the browser sent both anyway, because nothing in it had ever asked. Settings now has a Privacy group with the three
  switches, and they behave the way the desktop's do: "could not ask the server which settings this account has: <reason>"
  with "try again" when the ask fails, "asking the server which settings this account has" while the first answer is on its
  way, and the account's own values once it answers. A save that did not take puts the switch back and says "these settings
  did not change: <reason>".
- The gate is in the engine, not only in the card: typing frames and read receipts are not sent unless the account's
  settings allow them, they start off until an answer arrives, and the engine reads them when it connects, so a tab whose
  settings card was never opened still respects them.

What was and was not run:

- The web client builds in this sandbox for the first time: the wasm crypto step needed wasm-bindgen 0.2.130, which is not
  installed by default and was fetched from its own release page. `npm run check` reports 0 errors and 0 warnings, and the
  whole web test suite passes: 22 files, 92 tests, including the end-to-end test that a hidden tab does not tell the other
  person a message was read - the test that fails if the receipt gate is wrong.
- Proven on the built web client from this tag's tree (git b50aaac5f760be5fbe3a5d87833e8aa5f1899744, served from
  the production build, driven in Chrome): with the account's typing indicators off, the card shows On, On, Off with no
  sentence; with the server stopped, /healthz confirmed down and the page reloaded, it reads "could not ask the server
  which settings this account has: Can't reach the server." with "try again", and the switches below read Off - this tab's
  own state rather than the account's values. The marker "proof 12:22:00 web-0.12.45" was typed into the app's composer in
  the same session. Frames: /tmp/desk-web45-2-privacy-online.png, -3-privacy-offline.png, -4-marker.png.
- Android and iOS still do not draw these switches.

Kokogram 0.12.44 keeps the card up until the answer comes back for the actions that cannot be undone.

What is new:

- Deleting the account and changing the password closed their card before the server had answered. A failure then left
  nothing on screen but a notice that closes itself, and the card with the words in it was gone - for the two actions a
  person is most likely to want to retry. The card stays now, with the reason in it: "the account was not deleted:
  <reason>" or "the password was not changed: <reason>", in the person's terms, with the transport detail in the log.
- Signing out and saving a picture to disk had the same shape in the notice: a failure now stays until it is dismissed, and
  says "you are still signed in on this device: <reason>" or "that picture was not saved: <reason>".
- With that, nothing in the desktop client reports a failure through a notice that closes itself, and the generic
  message that carried them all is gone.

What was and was not run:

- Proven on the published AppImage from this build: sha256
  740d3944bec0d267fa9c803fdab07270a826a1ea3dd01a74196c9fbb36cf6dad, verified against the release's SHA256SUMS, the
  running process confirmed as the AppImage's own extracted binary, marker "proof 12:19:47 shipped-0.12.44" typed into the
  app's window. With the server stopped and /healthz confirmed down, the delete-account card stays up with the username still
  in its field and "the account was not deleted: the server could not be reached" in the card, and it is still there
  fourteen seconds later.
- The sentences are `action_refusal`, tested: the server's own words survive, a URL and "os error" do not.

Kokogram 0.12.43 puts a notice in the strip beside an open card, and draws it above the card.

What is new:

- 0.12.42 moved a notice to the top left when a card was open, and the drive on that published build showed it was still
  not readable: the card is 420 wide and centred, so the notice ran under it and read "start with the computer was not
  chan". It now sits in the strip beside the card, capped to that strip's width so the sentence wraps instead of running
  under the card, and it is drawn above the card as well, so neither can cover the other.

What was and was not run:

- Driven on a build of this tree before the cut, and proven on the published AppImage from this build: sha256
  0fab2069ae9156618e7e02a72c7b8030e22f1934ae31d723d4060b18bf31e5b8, verified against the release's SHA256SUMS, marker
  "proof 11:56:32 shipped-0.12.43". The autostart entry is made unwritable, the toggle is pressed, and twelve seconds later
  the frame shows the whole sentence wrapped in three lines beside the card, the switch still on, and the notice still up.
- On a window narrow enough for the card to take the whole width there is no strip to put the notice in; it draws above the
  card in that case, which is why both changes are in this cut rather than only the width.

Kokogram 0.12.42 puts a notice where a card cannot cover it, and says the start-with-computer failure in words.

What is new:

- 0.12.41 stopped failure notices closing themselves, and the drive on that published build showed the next fault: the
  Settings card is drawn over the middle of the window, so the notice underneath it read "start wi ... (os error 21)" -
  half the sentence hidden, and the half that showed was the system's own error number. With a card open the notice now
  sits at the top left, where nothing is drawn over it.
- The start-with-computer reason says "the system would not take the setting" instead of the raw error, which goes to the
  log. It is the same rule the other reasons follow: what a person reads is a sentence, what a maintainer reads is the log.

What was and was not run:

- The drive for this build has not been run yet at the time this cut was made; the page is updated with what it showed once
  it has run.
- The placement change touches every notice drawn while a card is open, which is the same window state the sign-in card
  uses; the sign-in card draws the notice inside the form as well, so it is not affected.

Kokogram 0.12.41 keeps a notice that says something did not happen until it is dismissed.

What is new:

- The notice at the bottom of the window closes itself after eight seconds. That is right for a confirmation - "copied" -
  where closing loses nothing, and wrong for a failure: a message that was not deleted, a picture that was not copied, the
  start-with-computer setting that was not changed each said why in that notice and then took the reason away, leaving the
  action that did not happen with no word about it. Those notices stay now, until the person dismisses them or Esc closes
  them. The confirmations still close themselves.
- The start-with-computer reason no longer carries the raw system error; the copy and delete reasons say what happened in
  the person's terms.

What was and was not run:

- Proven on the published AppImage from this build, sha256
  71e00c483d1feec8f3b1f1662312568cce489cdc3eaca6a2cedd6789f172059a, verified against the release's SHA256SUMS, marker
  "proof 11:18:25 shipped-0.12.41": the autostart entry is made unwritable, the start-with-computer toggle is pressed, and
  the notice is still on screen twelve seconds later - four past the eight it used to close in.
- That drive also showed two faults of its own on this build: the notice is drawn behind an open Settings card, so it read
  "start wi ... (os error 21)", and the reason carried the system's error number. Both are fixed in 0.12.42.
- The rule is `notice_expires`, with a test for both directions: a confirmation closes, a failure does not. The test was
  watched failing under a mutation that ignored the flag before it was watched passing.

Kokogram 0.12.40 revokes a device and then asks what the account has, instead of asking both at once.

What is new:

- Pressing "revoke" sent the revoke and the reload of the device list at the same moment. Whichever the server answered
  first decided what the card showed, so the list could come back before the revoke had landed and go on showing the device
  that was just revoked - or, when the revoke was refused, keep it with the reason in a notice that closes itself. The
  reload now happens after the answer, and a revoke that did not happen says so in the card: "that device was not revoked:
  <reason>", with "the other devices were not revoked: <reason>" for the revoke-all.
- The reason is in a person's terms; the URL and the connection error go to the log.

What was and was not run:

- Proven on the published AppImage from this build, sha256
  0cb8bada816be4d4fcb035654edf131e400fabc329187cb67a62f24b6c7eca79, verified against the release's SHA256SUMS, marker
  "proof 10:49:40 shipped-0.12.40": the card lists "unknown device" with "revoke" and "desktop (this device)"; pressing
  revoke leaves only "desktop (this device)", with no row behind it and no sentence. The second witness is the revoked
  device's own token, which answers "not signed in" afterwards - the device really went.
- The failed-revoke sentence was proven the same way, in a second drive on the same published binary (marker
  "proof 10:55:33 shipped-0.12.40"): the server is stopped, /healthz confirmed down, the card reopened and its devices ask
  fails, and pressing revoke on "unknown device" leaves both devices listed with "that device was not revoked: the server
  could not be reached" under them.

Kokogram 0.12.39 keeps the reason a message did not leave the composer with the message.

What is new:

- A send the core refused - the words longer than a message may be, a session that is gone, a client that was busy - left
  the words in the composer and put the reason in the notice that closes itself in a few seconds. The person was left with
  a message that did not go, the reason gone, and no sign of which of those it was. The reason now sits directly above the
  field, under the words it is about, and stays until a send goes through.
- The reason is said in a person's terms: "that message was not sent: message is longer than 4000 bytes". The URL and the
  connection error go to the log, as they do on the blocked and device cards.

What was and was not run:

- Proven on the published AppImage from this build, sha256
  271714ed2b1c43fb20f7d5f4feecbfdc3ded76a4479e952ea363f33ff2a937c6, verified against the release's SHA256SUMS, marker
  "proof 10:29:05 shipped-0.12.39": 4200 bytes are pasted into the composer and Enter is pressed. The frame taken eight
  seconds later still shows the words in the field and "that message was not sent: message is longer than 4000 bytes".
- The other three failures that still end in the closing notice - a delete the core refused, a copy that failed, and the
  start-with-computer toggle - are unchanged by this cut.

Kokogram 0.12.38 opens the privacy switches where the device actually is, and says when it could not ask.

What is new:

- 0.12.37 stopped the privacy settings being read from this device's memory when the account could not be asked, and
  stopped the device sending typing indicators and read receipts until the account's settings are known. The card was left
  drawing this device's old starting values, all on, so a start with no server showed three switches on while the device
  was sending none of it. The switches now open where the device is, all off, under the sentence that says why.
- The sentence sits above the three switches: "could not ask the server which settings this account has: <reason>" with
  "try again". It is drawn whether or not the card has been scrolled.

What was and was not run:

- The 0.12.37 drive showed the sentence was there and the switches were not: with the account's typing indicators off and
  the server stopped, the restarted app drew "on" for both switches. That is what this cut changes.
- Proven on the published AppImage from this build, sha256
  c7b2e696cd90672cc84f803958000e8d6a297a0f75b58a911d29ad5df0716849, verified against the release's SHA256SUMS, marker
  "proof 09:53:57 shipped-0.12.38": online the card shows typing indicators off with no sentence; after the server is
  stopped, /healthz confirmed down and the app started again, it reads "could not ask the server which settings this
  account has: the server could not be reached" with "try again" above three switches, all off.
- The desktop is the only client with these switches. Android, iOS and the web client do not draw them, and the ffi method
  returns the failure for a client that adds them.

Kokogram 0.12.37 stops the privacy switches from reading this device's defaults as the account's, and stops the
device sending what the account turned off.

What is new:

- Settings' three privacy switches were drawn from values the client keeps in memory. That read fails whenever the server
  cannot be reached, and after a failed read the memory holds the defaults, which were all on. A person whose account has
  typing indicators off, starting the app with no server, saw all three switches on and was told nothing.
- It was not only the drawing. The same values decide what this device sends, so that start sent typing indicators and read
  receipts the account had turned off. The defaults are all off now: nothing of that kind is sent until the account says
  otherwise, which is the right way round for a privacy switch.
- The card says what happened: "could not ask the server which settings this account has: <reason>" with "try again" above
  the switches, which keep showing what this device will actually do. "nobody blocked" and an empty device list are the
  same fault in the two cards above it, and both were fixed earlier.

What was and was not run:

- The defect was proven on the published 0.12.36 AppImage: with the account's typing indicators off and the server up, the
  card shows "off"; after stopping the server, confirming /healthz down and starting the app again, the same card showed
  every switch on while the two cards below said they could not ask.
- The fix's own drive on the published AppImage from this build (sha256
  f5b457d84c79e7cd00c1002fd5c5737d2f0de9e24d06bdc566ddd97565eae21a, verified against the release's SHA256SUMS, marker
  "proof 09:37:26 shipped-0.12.37") showed the sentence where it belongs and the switches still wrong: with the account's
  typing indicators off and the server stopped, the restarted app drew "on" for both switches, because the card kept
  opening on this device's old all-on defaults. That is fixed in 0.12.38.
- The Kotlin bindings are regenerated and `compileDebugKotlin` passes. No Android, iOS or web screen draws these switches
  yet; the desktop is the only client with them.

Kokogram 0.12.36 says when it could not ask which devices are linked.

What is new:

- Settings -> Linked devices showed nothing at all when the server could not be reached. The card asked the server for the
  list, got a failure, and drew the failure as an empty list - so a signed-in account with two devices on it looked like an
  account with none, and the one card that could have told someone a device they did not recognise was there said the
  opposite. It now keeps the list that last arrived and says why the new ask did not: "could not ask the server which
  devices are linked: the server could not be reached", with "try again" under it. A first ask still in flight says
  "asking the server which devices are linked" instead of nothing. Neither state can be read as "no devices are linked".
- The Blocked card directly above it was already doing this. This was the card that had been left out.

What was and was not run:

- The desktop drive ran against the published AppImage from this release, sha256
  dd6c39b9617d80acb2277e50d8a9cbdf94a9e8e53e2d2d0ea77d70f1ed06f266, verified against the release's SHA256SUMS, with the
  marker typed into that run's window. Online the card lists both devices and "revoke all other devices"; with the server
  stopped and /healthz confirmed down, the same card keeps that list and adds the sentence and "try again".
- "try again" is wired to a fresh ask and is not clicked in that frame, so what it does with the server back has not been
  driven on this build.
- kokogram-ui: 44 tests, all passing. The new guard was watched failing (the line returning the list on a failed ask) before
  it was watched passing.
- The core was not changed: this is the desktop client's rendering of a failed ask. Android, iOS and the web client were not
  touched by this change and were not re-driven.

Kokogram 0.12.35 puts a picture's refusal under the picture, where it can be read.

What is new:

- The reason a set or removed picture did not take was drawn at the end of the Settings card, below the Privacy section,
  so the picture row itself showed nothing and the reason sat off the bottom of the view. The row and its reason are one
  column now: a failed set or remove says so directly under the picture field.
- The sentence covers a picture file that could not be read. A picture set while the server is unreachable is queued and
  sent when the server is back, by design, so this sentence is not about the network.

What was and was not run:

- The desktop drive ran against the published AppImage from this release and shows the picture row with its reason under
  it. No frame shows the sentence firing, because the case it covers needs a file that cannot be read, not a stopped
  server.
- The iOS tests and the IPA both ran in this build's run, which was green.
- Android, iOS and the web client were not touched by this change.

Kokogram 0.12.34 keeps the answer when a profile picture was not set.

What is new:

- A picture the account did not take was reported in a notice that closes itself in a few seconds, while the line under
  the picture promises it goes to your other devices. The answer is kept now: a failed set or remove puts "this picture is
  not on your account yet: <reason>" under the picture row, cleared when a later set or remove goes through.

What was and was not run:

- The desktop drive ran against the published AppImage from this release, and what it showed is the finding this cut
  carries: the sentence was drawn at the end of the card, below the Privacy section, so the picture row showed nothing at
  all. Its placement is fixed in 0.12.35.
- The iOS tests did not run in this build and no IPA was built: no macOS runner came.
- Android, iOS and the web client were not touched by this change.

Kokogram 0.12.33 carries the blocked list's failure to every client, and stops two switches showing a value the
server never took.

What is new:

- The desktop's three states for the blocked list (could not ask, with the reason; asking; nobody blocked) now reach
  Android, iOS and the web client. The ffi returned a plain list, so a failed ask was flattened back to an empty one there
  and every client told the same confident lie the desktop had just stopped telling. It returns the failure now, the
  Kotlin bindings are regenerated, and each client says it could not ask instead of answering.
- The privacy switches had the same fault in another place: a switch was set on screen before the save, and a save that
  failed was reported only in a notice that closes. The switch stayed on a value the server never took. It goes back to
  what the account still has, and the reason stays beside the switches: "these settings did not change: the server could
  not be reached".
- The appearance controls promised "saved on your account so your other devices follow" and dropped the account's answer.
  A change the account did not take now says "this change is on this device only: <reason>" under those controls.

What was and was not run:

- The desktop's blocked card keeps the three states proven on 0.12.32's published AppImage; this cut did not change it.
- The privacy switches were driven on a build of this tree before the cut: with the server stopped and confirmed down,
  turning a switch off leaves it on and shows the sentence. They were not driven on the published binary of this release.
- The appearance sentence was not driven on any build.
- Android: `compileDebugKotlin` passes with the regenerated bindings; the app was not run.
- iOS: the Swift change was written without a local build (there is no Xcode here, and the bindings are generated in CI).
  This build's run compiled it and its tests passed.
- Web: type-checked by inspection only. `npm run build` needs a wasm step that does not run in this sandbox, so the web
  change was never built here.

Kokogram 0.12.32 says the blocked card is asking, and keeps the reason inside the card.

What is new:

- Two faults in 0.12.31's blocked card, both found on that build after it shipped. The failure sentence outlived the ask
  that produced it: after one failed ask, reopening Settings drew "could not ask the server who is blocked" while a fresh
  ask was still in the air. And the reason and "try again" shared one row, so the reason pushed the action past the card's
  edge and there was no way to recover. Opening the card now clears the last ask's outcome, the sentence takes the width
  with "try again" under it, and the last list that arrived stays under either sentence, so the names can still be read
  and unblocked.

What was and was not run:

- Proven on the published AppImage from this release, all three states in one drive: with the server killed and /healthz
  confirmed down the card reads the reason with "try again" fully inside the card and alice still listed; with the server
  stopped mid-ask (SIGSTOP, so it accepts the connection and never answers) it reads "asking the server who is blocked";
  after SIGCONT the same open dialog fills in alice and the sentence goes away.
- The iOS tests did not run in this build: no macOS runner came. The IPA was built.

Kokogram 0.12.31 says it could not ask who is blocked, instead of saying nobody is.

What is new:

- Settings' Blocked card drew a failed ask as "nobody blocked", which is a claim about the account that the ask never
  established. It says "could not ask the server who is blocked: <reason>" with "try again" beside it, "asking the server
  who is blocked" while the first answer is still on its way, and "nobody blocked" only when the server answered and the
  answer was empty.

What was and was not run:

- The defect was proven on the published 0.12.30 AppImage: alice is blocked and the chat says so, the server is stopped
  and /healthz confirmed down, Settings is opened, and the card read "nobody blocked".
- The fix was driven on a build of this tree before the cut. The published 0.12.31 was then driven and had two faults of
  its own, both fixed in 0.12.32: the failure sentence outlived its ask, and the reason pushed "try again" off the card.
- The ffi still returned a plain list, so Android, iOS and the web client kept the old behaviour in this build. That is
  0.12.33.
- The iOS tests did not run in this build: no macOS runner came. The IPA was built.

Kokogram 0.12.30 names the picture formats that work, and makes a marker frame show the marker.

What is new:

- A refused picture said only "That picture format is not supported." It names the formats that work now, backed by a
  test that decodes a picture in each of them, so the list is not a guess about what the image library was built with.
- The attach card comes back with the path still in its field, the reason under it, and the caption still in the composer.
  The caption is only cleared once the core has the message, where before it was cleared whether or not anything was sent.
- The marker helper the desktop drives use had been manufacturing proof: two marker frames from earlier picture drives
  were byte-identical across two runs with different marker text, because no marker was ever typed into either. It now
  takes a frame after the click and before the typing and requires the composer field to change between them.

What was and was not run:

- Proven on the published AppImage from this release, with the marker visible in the field: the card comes back with the
  path in it and the format sentence under it.
- The new marker guard was watched refusing a frame where the marker never landed, before it was watched passing one.

Kokogram 0.12.29 squares the composer's corners under the mention row, and a cut takes a lock.

What is new:

- The mention row sits above the composer, and the composer's top corners stayed rounded, so the box's border curved in
  under it. The top edge runs straight now, the way the reply strip's does.
- A cut takes a lock. A second cut stops rather than racing the first, and a lock left behind by a killed cut is taken
  over with a line saying so. This is not theoretical: 0.12.28's cut was reported terminated while it was still running
  in its own session, went on to tag and push, and the tag that shipped came from the run that had been written off.

What was and was not run:

- The mention corner was pressed on the published AppImage from this release, beside the previous one in the same drive.
- The lock was driven both ways: a second attempt refused four seconds into the first, a stale lock with a dead pid was
  taken over, and a dry run then passed end to end.
- The iOS tests did not run in this build: no macOS runner came. The IPA was built.

Kokogram 0.12.28 says when pin, mute or archive did not happen.

What is new:

- Pressing pin, mute or archive while the server refused used to redraw the row and say nothing, so a person could believe
  a chat was pinned, muted or archived when the account had not taken it. Each refusal now says so where it was pressed,
  with a way through.

What was and was not run:

- Pin and archive were pressed on a build of this tree before the cut, not on the published binary of this release.
- The archive behaviour was checked on the published AppImage: an archived chat is reachable through "show archived", and
  the header where you land offers "unarchive" in place of "archive".

Kokogram 0.12.27 tells you when a block did not happen.

What is new:

- Pressing block when the server cannot be reached used to change nothing at all: no banner, no sentence, no sign that the
  block had not happened, while the person you meant to block could still write to you. The chat now says "alice is not
  blocked: the server could not be reached" right where you pressed it, with "try again" beside it, and pressing that once
  the server is back carries the block through - "You blocked alice. Their messages are refused."
- The same sentence appears in Settings above your blocked list, where the row that did not appear would have been.
- An unblock that fails says "alice is still blocked", with the same way back.
- The reason is said in words rather than transport detail: "the server could not be reached", "the client was busy",
  "something went wrong on this device", or the server's own words when it refused for a reason of its own. The URL and
  the connection error go to the log instead.

What was and was not run:

- The desktop drive, before and after, with the server killed at the moment of the block: on 0.12.26 the chat looked
  exactly as it had before the press; on this build the sentence appeared, and pressing "try again" with the server back
  left the blocked banner and closed the composer.
- The Settings surface shows the same sentence from the same state and has not been driven separately.
- iOS is untouched.

Kokogram 0.12.26 keeps a group card when the group cannot be made, names the member it refused, keeps what you typed
when it refuses, and says a failed removal in words a person can read.

This carries the group-card work tagged as 0.12.24 and 0.12.25, neither of which was released: 0.12.24 was cancelled
before it published because of a broken removal sentence, and 0.12.25 failed its build because its lock file still named
the previous version.

What is new:

- Making a group that the server refuses - a member who blocked you, for instance - leaves the new-group card on screen
  with the group name and the members still in it.
- The sentence names the member and says what was happening: "alice cannot be added to this group: one of you has blocked
  the other".
- Adding a member in the members card keeps the name in the field when it is refused, and clears it when it works.
- A removal that fails says what that means: "alice is not in this group", or "that person is not in this group" when no
  name was typed.
- While the new-group or members card holds a refusal, a click beside it and Esc leave it alone. Its own close control
  still closes it.

Kokogram 0.12.25 keeps a group card when the group cannot be made, names the member it refused, and says a failed
removal in words a person can read.

This carries the group-card work that was tagged 0.12.24; that release was cancelled before it published because its
removal sentence read "alice was not removed: not found". 0.12.25 replaces it: "alice is not in this group", or "that
person is not in this group" when no name was typed.

Kokogram 0.12.24 keeps a group card when the group cannot be made, and says which member and what happened.

What is new:

- Making a group that the server refuses - a member who blocked you, for instance - now leaves the new-group card on
  screen with the group name and the members still in it. Before, the card closed and the refusal came back into the
  new-chat card, so what you saw was a username field holding your group's name and a sentence about messaging somebody,
  with the members gone.
- The sentence is about the thing you were doing: "alice cannot be added to this group: one of you has blocked the other".
  Adding someone to a group is not messaging them, and the old wording said it was.
- Adding or removing a member no longer reports through a toast that expires. The reason sits under the field in the
  members card, and a removal that fails says so by name.
- While the new-group or members card holds a refusal, a click beside it and Esc leave it alone. Its own close control
  still closes it.

Kokogram 0.12.23 keeps the card when a chat cannot be made, instead of letting the next message go somewhere else.

What is new:

- Asking for a chat that the server refuses - a person who blocked you, for instance - now leaves the card on screen with
  the name still in the field and the reason under it: "you cannot message this person". Before, the card closed, a toast
  said the same words for four seconds, and the composer was left in the chat you were already in. If that was your notes
  to self - where the app opens after you sign in - your next message was accepted there and drawn as delivered while you
  believed you were writing to somebody else. Nothing about the send was wrong; the chat was.
- The card is modal, so while it is up the composer behind it cannot be typed into. Lift the block and press the card's
  check again and the chat opens with the name you already typed, with nothing to retype.
- While it holds a refusal, a click beside the card and Esc leave it alone. Its own close control still closes it. A
  stray click used to be able to take the sentence away and leave you back in an ordinary chat with no explanation.

Where the refusal lives, and where it does not: there is no chat to show it in, so the card is the only place it can live.
Dismissing the card is the end of that attempt, and nothing about it remains on screen afterwards. A toast that expired
told you nothing at all; the card tells you at the moment you can act on it.

What was and was not run:

- CI on 885431e: green (server, core end-to-end, web, Android, secrets scan).
- The desktop card itself has no automated test. It was driven end to end twice on a build of this commit under Xvfb:
  the blocked attempt leaving the card open with the refusal in it, and the same card retried after the block was lifted
  through the server API, opening the chat and delivering the message to a second signed-in client, which drew it and
  raised a notification. Both runs are recorded as frames, not as assertions.

Kokogram 0.12.22 tells a signed-out device why it was signed out, and draws the block it used to only enforce.

What is new:

- A device that was signed out is told the cause: "this device was signed out because the account was recovered on another
  device", or that it was signed out from another device, or that it signed out here. It used to say "invalid or revoked
  token", which is true and tells a person nothing they can act on. A token this server never issued still gets the old
  words, so nothing is invented for a session it cannot explain.
- A blocked conversation says so, for as long as it is true, with an unblock beside it. Before, the only sign was the
  "block" button disappearing, and the blocked list was only read when Settings opened, so a restart produced a chat that
  looked ordinary. There is also no field to type into while the block holds.
- Signing out asks first, with words on both buttons rather than two glyphs, and says what it costs this device.
- The window never opens wider than the screen it opens on. A window manager usually fits it; without one, the right-hand
  controls used to sit off the edge.

What was and was not run:

- Server suite: 103 tests, 0 fail. Core end-to-end: 10 passed. Desktop: 26 passed.
- Revocation: every path that reads devices was watched failing with its filter removed - authentication, device lookup,
  the device list, the mailbox, both bundle queries and envelope targeting - in `a revoked session is refused on every path
  that reads devices`.
- Driven on a desktop build of this tree: the recovered device's login screen with the cause; the sign-out dialog and the
  sign-out behind it; a blocked conversation after a restart; the autostart switch in four states.
- Not driven on the released binaries at the time these notes were written: the frames sent with the release are the ones
  to check.
- The window sizing is Linux/X11 only. Under Wayland the compositor sizes the window; Windows and macOS are unchanged and
  untested.
- Android, iOS and the web still show the generic "invalid or revoked token" for a revoked session. They keep it until
  their sign-in screens are next touched, and `docs/claims.md` says which client says which sentence.

Kokogram 0.12.21 draws the desktop's refusal, and puts it where it can be read.

What is new:

- The desktop now shows "you cannot message this person" when a send is refused. The sentence was already there in 0.12.20;
  what was missing was that it reached a screen. The connection event cleared the notice field, and the client re-announced
  that event on nearly every view, so the notice was set and wiped before a frame could draw it.
- That re-announcement was itself the defect. The event stream was keyed by the address of a value built beside the core, so
  it was torn down and rebuilt on almost every view; the core's own log shows one connect and no replayed welcome while the
  window counted 1012 "connected" events in 35 seconds. The stream is now built once.
- The toast sits above the composer rather than over the message field, so the first thing a person sees is not their own
  input box being covered.

What was and was not run:

- `cargo test -p kokogram-ui`: 25 passed.
- Driven end to end on a debug build of this tree against a real server: with the block in place, the frame taken after the
  send differs from the frame taken before it, and stays the same across three captures taken seconds apart. Before the fix
  those frames were byte-identical.
- Not yet driven on the released AppImage: the frame published with this release is the one to check, and it will be sent
  with the drive that produced it.
- The notice's own lifetime - that it leaves after its time is up - has not been watched expiring. The path is there and
  untested; `docs/claims.md` says so on that row.

Kokogram 0.12.20 tells a blocked sender something they can act on, and the claims list grows.

What is new:

- A blocked person's message is refused with "you cannot message this person" instead of the word "forbidden". The refusal
  itself is unchanged and is the server's; what changed is that the person reading it learns something. The server does not
  say who blocked whom, because it cannot honestly tell whether you blocked them or they blocked you, so the message does not
  claim to know.
- `docs/claims.md` gained the sentences nobody had written down: what the server actually stores for the look, the desktop's
  "start with the computer" switch (not checked), and the phone's connection words (covered on the JVM, never driven on a
  phone). Every row now says whether something ran and what it was.

What was and was not run:

- `a refusal says something` in the server's unit tests: a block becomes a 403 with those words, another forbidden case keeps
  its own words, and a forbidden with no message still says "forbidden".
- Driven end to end: with a block in place, the second account's client now reports
  `Server("you cannot message this person")` where it used to report `Server("forbidden")`, and the same send goes through
  after an unblock.
- The recovery half of "it restores access, not lost message history" is asserted in the end-to-end test but has never been
  watched failing; `docs/claims.md` says so on that row rather than leaving it implied.
