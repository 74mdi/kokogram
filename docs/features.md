# Features, client by client

Every client is supposed to do the same things. This table is the check, and it is deliberately
unflattering: a cell says how the feature was verified, not that it probably works.

- **run** - exercised end to end on this machine: two accounts, a real server, the real client.
- **render** - the client's own code drew it and the picture was looked at (Robolectric on Android,
  a UIKit render test on iOS). It proves what it draws, not that the flow works on a phone.
- **harness** - the platform's own test harness drove it in CI and asserted the screen it produced: Robolectric on
  Android, XCTest on an iOS simulator. It proves the wiring and what the screen says, not that the flow works on a
  phone. A green job that runs no test of that feature is not harness; it is compile.
- **compile** - there is a control a person can touch to reach the feature, and it builds in CI. Nothing
  more has been seen. If you cannot name the thing a person touches, the cell is not compile, whatever
  the core exports.
- **receive only** - the client draws the result but has no control to produce it.
- **absent** - the client does not have it.

Every cell below was true when it was written. Two of them are worth dating, because a table like this rots silently:

- **The iOS column was last compiled in 0.12.7.** Everything added to the iOS app after that commit - the visibility
  wiring, the muted count, the archived section, the list order, the connection line, the signed-out path, the
  key-changed and decrypt-failed alerts - has never been built by anything: the iOS cron has never produced a scheduled
  run, and the macOS runner was refused on the 0.12.9 and 0.12.10 releases. So the iOS cells read "compile" because the
  code has a control a person can touch and it built once, not because anything since has been seen.
- **The emulator nightly runs, hours late.** `android-emulator.yml` asks for 03:00 UTC and GitHub has handed it out
  between 09:36 and 11:01 UTC on every one of the last six days. The runs in the Android cells are real; the time they
  arrive is not the time the cron says.

| Feature | Web | Desktop | Android | iOS |
| --- | --- | --- | --- | --- |
| Text messages, send and receive | run | run | run on emulator, nightly (the screens are driven by `AppFlowTest`: sign up on the app's own sign-in screen, the recovery gate, the note to self, type a message, send it, and the message is on the screen afterwards; the same job's `CoreDeviceTest` drives the core on a device: `CoreDeviceTest` drives the core: `theCoreSignsUpAndAMessageRoundTrips` sends into the note-to-self chat, and `twoAccountsExchangeAMessageOnTheDevice` has a second account open the conversation and send first, which is the prekey path a note to self never touches. The run for 51db6e6 executed six tests with none failing. The screen test hosts the app's own `Root` in the test's composition rather than launching `MainActivity`, because the activity stayed STARTED behind the notification permission dialog with no composition the test could see - `docs/decisions.md` says so) What the phone shows while a message is not yet delivered is its own claim: a queued message reads "sending", and one the server refused reads "not sent - tap to try again" with the words still on the screen (`PendingItem` in `Chat.kt`, proved by `PendingMessageTest` on the JVM and by `a_refused_message_is_kept_and_says_it_failed` against a real server, which refuses, keeps, marks and then delivers after an explicit retry). Before 0.12.4 a refused message disappeared from the chat after the composer had cleared, so the words were lost and only a banner that goes away said anything. | harness (`TextRowUITests` on a simulator, both directions: the message this app sends is asserted in the other account's core before the frame is taken, and the answer that account sends has to appear here without the phone being touched. Run 53105294126 executed the scene with none failing; `text-sent-8788209.png` is the thread after this app sent, `text-received-8788209.png` shows both messages in the thread - out and in, in one picture. What it does not prove: a real keyboard, a real device, or anything about delivery to a phone that is not a simulator) |
| Reply to a message | run | run | run on emulator, nightly (`AppFlowTest` chooses reply from the message menu, sends the answer and checks the words of the original now appear twice - in its own row and inside the answer's quote; the run for 6f842b4 executed six tests with none failing) | harness (`MessageMenuUITests` on a simulator: tapping the message opens its menu, choosing reply seeds the composer, and the answer is asserted in the other account's core for its meaning - its `replyTo` is the id the original arrived as there, not merely that something arrived. Run 53109573188 passed this step and wrote `menu-reply-8790421.png`: the answer sits above the original with the original quoted inside it. What it does not prove: a real device or a real keyboard) |
| Edit your message | run | run | run on emulator, nightly (`AppFlowTest` long presses the message, chooses edit, rewrites it and finds the new words in the row, which now carries `edited`; the run for 37f8a1f executed six tests with none failing) | harness (`MessageMenuUITests` on a simulator: the same menu's edit rewrites the message, and the other account's core is asserted to hold one row with the new text and none still holding the old - an edit that arrived as a second message fails there. Run 53109573188 passed this step: `menu-edited-8790421.png` shows the row rewritten in place, still one message, still carrying its quote) |
| Delete your message | run, undo holds it five seconds | run, undo holds it five seconds | run on emulator, nightly (`AppFlowTest` chooses delete from the message menu, waits for the strip with `undo` - which is what says the choice reached `Model.delete` - and then for the tombstone; the run for 56ccfd6 executed six tests with none failing and the whole test took seventeen seconds) | harness (`MessageMenuUITests` on a simulator: choosing delete holds it five seconds, the held row is dragged out of sight so its cell is recycled, and after the hold the other account's core has to hold that row marked deleted with no live row left holding the text - the model assertion first, the screen after it. Run 53128674261 passed the scene and `menu-deleted-8801369.png` shows the bare "message deleted" tombstone with the twelve filler messages above it. Run 53111803726 was the first pass of the scene and 53114210590 the first pass with the row scrolled away. The first run of the scene failed because the assertion asked the other core for a row that was edited and deleted at once, which `mark_deleted` can never produce because it clears the content (`cache.rs`); the hold was not the fault and `docs/decisions.md` records that) |
| Pictures in a message | run | run | run on emulator, nightly (`PictureRowTest` makes a real PNG, puts it in the device's Pictures collection and sends it through the app's own `Model.sendPicture`, then asserts three things rather than one: the row with its caption, the picture the row draws from the core, and the same bytes arriving in the other account's core - a picture only the sending phone can see is a local echo. Run 53098766521 executed the scene with none failing; `picture-sent.png` shows the picture in the thread under the sender's name with the caption beneath it. The system picker itself is not driven: it is Android's own chooser, and what a choice does is call `Model.sendPicture` with a content uri, which is what the scene does. The size rule, measured from the frames rather than read off the code: a picture is drawn to fit a box 320 dp wide and 280 dp tall, and the aspect is preserved, never cropped - on a 1080 by 2209 frame a 1600 by 1200 source came out 670 by 503 pixels, which is 4:3 to the pixel. A 96 by 96 source came out 670 by 670. And a 24 by 24 source also came out 670 by 670 before this rule was fixed, because the Android rule scaled small pictures *up* to the box: a thumbnail drawn 28 times its own pixels. The box is a cap on all three clients now - the smaller of the picture's own size and the box, aspect preserved, never cropped, never enlarged past the source. Android takes the picture's own size as its pixels divided by the screen density (`picturePreviewSize`, `Pictures.kt`) - without that division a 96 pixel picture would be drawn 96 dp, which is 288 pixels on a 3x screen, an upscale wearing the picture's own size as a disguise; the web already capped at `min(100%, 520px)` with `width:auto;height:auto` (`.pic`, `app.css`); iOS at `min(1, 240/width, 240/height)` (`setPicture`, `ChatViewController.swift`). The three boxes differ because the screens do; the rule does not. The web's half is measured in a browser as well as read off the stylesheet: `web/e2e/picture-size.mjs` renders a row at 780 wide with the app's own `.pic` rule and a real 24 pixel PNG and a real 1600 by 1200 one, and reads the rectangles - 24 by 24 and 520 by 390, so the small end is not upscaled there either) | harness |
| Profile pictures | run | run | run on emulator, nightly (`AvatarRowTest` drives both directions: the other account publishes a picture this app has to receive and draw, and this app publishes one the other account's core has to hold. Run 53104137666 executed the scene with none failing; `avatar-received.png` shows the picture in the chat's top bar - a 64 by 64 source drawn 74 by 74 pixels in a 1080 wide frame, measured by scanning the frame for its colour. The first run of the scene failed for a reason worth keeping: the bytes arrived and the frame still showed the grey initial, because `Avatar` decoded once and remembered the result keyed on the account state, and an avatar arrives as a message rather than a state change. It is keyed on a counter bumped by the events that can carry a picture now, and the frame in this run is the proof that the fix draws) | harness |
| Small groups | run | run | harness (`SheetBodyTest` drives `GroupMemberRow` on the JVM - the row hoisted out of `GroupMembers` into `SheetBody.kt` - and reads the screen: the owner's own row carries no control at all, a plain member's only control is `leave` and it reports them, the owner's control on someone else says `remove` and reports that person, and a member with no say over anyone sees nothing. Four tests. That is the rule a screen can get wrong without looking wrong, since a control the server refuses just appears not to work. What it does not prove: making a group, adding a member, or that a removal reaches the server - those need a phone) | compile |
| Mentions | run (`web/e2e/chat.mjs` drives it: the field keeps the text, Tab completes, the other account draws it) | run | run on emulator, nightly (`android-emulator.yml` runs `MentionImeTest.kt`: the composer's rules and a device's real text input, on a plain field rather than the chat screen) | compile (chips above the composer in `ChatViewController.swift`; the rules are unit-tested in `MentionTests.swift` in the iOS tests job. No device run yet: driving the field needs an XCUITest, which launches the app and so needs a signed-in session and a server, and a group to mention in - a project of its own, not a test added to this job) |
| Typing indicator | run | run | run on emulator, nightly (`TypingRowTest` signs a second core in on a device of its own, opens a chat with this account and says it is typing; the screen shows "<name> is typing" and then loses it by itself, because the server never says "stopped" and the app owns the five second window. Run 53093391152 executed the scene with none failing: `typing-shown.png` shows the line above the composer with the top bar and the other person's presence dot, `typing-cleared.png` shows the same chat without it. The first run of the scene failed with the line never appearing, and the cause was the scene rather than the app - a single typing frame sent while the second core's connection was still settling went nowhere, so the signal is repeated every second now) | harness (`TypingRowUITests` on a simulator, the same scene with a second core typing: run 53094480058 executed it and it passed. `typing-shown-8781971.png` shows "tx8781971 is typing" above the composer, `typing-cleared-8781971.png` shows the same screen after it cleared. Two frames because the claim has two halves; the second alone would show nothing) |
| Read receipts, showing | run | run | render | render |
| Read receipts, sending | run | run | compile | harness (`ReceiptRowUITests` on a simulator: the other account's device writes a message into the open chat, and the other core's `peerRead` for the chat has to move to that message's id - the receipt is the half a picture cannot show. Run 53128674261 passed the scene; `receipt-sent-8801652.png` shows the chat that was read. What it does not prove: a real device, or the setting that turns receipts off) |
| Pin, mute, archive a chat | run | run | run on emulator (`PinScreenTest.pinningAChatFromTheOptionsSheet`: the sheet's pin switch is tapped, reads On, the core agrees, and reopening the sheet draws it On from the state rather than from the tap; run 52332121213 executed ten device tests with none failing and none skipped, beside `CoreDeviceTest.pinningAChatIsKeptByTheServer` and `theNoteToSelfChatCanBePinnedToo` for the flag and the server). This cell was open for a day as a defect with no cause, and the cause was the core's blocking pool: with four blocking threads and one worker, every network call queued behind a task that never started, so no flag ever left the phone - the switch, the sheet and the model were right the whole time, which is why every JVM test passed while the phone did nothing. Three device runs settled it and `docs/decisions.md` records the readings. Mute and archive are the same control and the same call, but no device test drives them by their own name yet, so their half of this cell is the JVM tests `SheetUiTest.aSwitchInsideASheetReportsTheFlipWhenTapped` and `SheetPixelsTest`. Muting's effect is decided where each client raises its notification, and proved on both sides of the split: the core's `a_muted_chat_makes_no_sound` shows a muted chat raises no notification and an unmuted one does for the phone, the desktop and the iOS app, and the web - whose engine is its own TypeScript copy of the core's design, not the core - is proved by `engine.e2e.test.ts` (mute, send, no notify while the count moves; unmute, notify returns) and by the browser run in `web/e2e/notify.mjs`, which mutes from the options sheet and gets nothing from behind | harness (`PinRowUITests` on a simulator: the details screen's pinned and muted switches go on and the chat list has to say "pinned" and "muted"; archiving then has to move the chat out of the main list under "Archived (1)". Run 53164603426 passed the scene; `pinned-8821266.png` shows the list with Archived (1) and the chat gone from it) |
| Search in a chat | run | run | harness | harness (`SearchRowUITests` on a simulator: the other account signs in on a device of its own and writes two messages into the open chat, one holding the word; the chat's search button asks for that word and the thread then has to show the message that holds it - with the word marked and the time beside it - and the other message has to be gone from the screen. Run 53188930290 passed the scene, and the app's own line in `swipe.txt` says `SEARCH q=needle rows=1 queued=0`; `search-asked-8833534.png` and `search-8833534.png` show the one result with "needle" marked. What it does not prove: a real device. The scene's first two reds were its own, not the app's: a message typed into the composer is in the history only once the server has taken it, so a search asked in the same second read an empty history. The results list is the history, so a message still in this phone's outbox is not a result until it has been sent - which is what Android's sheet searches too) |
| Block a person | run | run | harness (`SheetBodyTest.theBlockActionSaysWhatTheTapWillDoAndReportsTheNewValue` taps the sheet's own block action on the JVM: it offers `block alice` while that person is not blocked and `unblock alice` once they are, and the callback gets the value the tap asked for rather than the one on screen. What it does not prove: that `Model.setBlocked` reaches the core and the server, or how it looks on a phone - the action lives inside a sheet that needs a `Model`, and `App` cannot come up under Robolectric, so the drawing was moved out into `BlockAction(peer, blocked, onSet)` in `SheetBody.kt` and that is what is driven) | harness (`BlockRowUITests` on a simulator: the block switch in the details screen has to stay on - it follows the server's answer, not the tap - the composer closes with "you blocked <peer>", and the other account's message into the chat ends failed in its outbox, which is the server refusing a blocked account. Run 53133606539 passed the scene; `blocked-8804102.png` shows the closed composer. The first run of the scene found a defect: walking back from details left the composer open, because `Core.block` emitted no event; fixed by emitting `StateChanged` from block and unblock (`core.rs`), handled in `ChatViewController`, with `viewWillAppear` as well) |
| Safety numbers | run | run | harness (`SheetBodyTest.theNumbersAreDrawnOneLinePerDeviceInGroupsOfFive`, `aPersonWithNoKnownDevicesSaysSoRatherThanShowingNothing` and `aChangedKeySaysMessagesAreHeldAndAcceptingCallsBack` drive `SafetyNumbers(peer, numbers, keyChanged, onAccept)` inside the real sheet on the JVM: one line per device in groups of five with the line naming who to compare with, "nothing to compare yet: their keys arrive with the first message" when there are none, nothing that warns while the key is unchanged, and on a changed key the line saying messages are held plus an accept action that calls back. The numbers in the test are the test's own, so where they come from - the core's per-device numbers - is proved by the web and desktop runs against a real second account, not here) | harness (`SafetyRowUITests` on a simulator: the other account signs in on a device of its own, both sides exchange a message so each has pinned the other's keys, and the details screen's number has to equal the one the other core computes for this device. Run 53157562838 passed the scene; `safety-8817887.png` shows the details screen with device 19's number in groups of five. The first passing run found a defect: the core already groups the digits in fives (`kokogram-crypto`), and the details screen grouped them again, cutting the groups in half; fixed to draw the number as the core gives it, the same line the desktop already had) |
| Notifications | run, look unverified (`web/e2e/notify.mjs`: a message in a chat that is not open raises one alert titled with the sender and carrying the text; the settings hide the text and turn it off; the click it installs opens the chat. The harness replaces the browser's `Notification` and reports the tab hidden, so the bubble itself was not seen) | run, look unverified | compile | compile |
| Theme, shape and accent | compile | run | harness (`AppearanceTest` draws the settings screen's three appearance controls on the JVM - `ThemeChips`, `AccentPicker` and `ShapeChips`, hoisted out of `SettingsSheet` into `Appearance.kt` because that sheet needs a `Model` - and reads the screen: every theme and shape the app offers is there and the current one is the one marked, a tap reports the value it was given, the accent row marks the theme's own colour when none is saved and a saved accent marks its own swatch, a full six-digit colour typed by hand is reported in the form the app stores, and a half-typed one says "use six hex digits" and saves nothing. Six tests. What it does not prove: that `Model.setAppearance` reaches the core and the server, or that the chosen theme then applies across the app - that needs a phone) | compile |
| Recovery phrase | run | run | compile | compile |
| Password recovery | run | run | compile | compile |
| Display name | run | run | harness (`ProfileFieldsTest` drives `DisplayNameField` on the JVM - the field hoisted out of `SettingsSheet` into `ProfileFields.kt` because that sheet needs a `Model` - and reads the screen: the hint while it is empty, exactly what was typed handed back, a paste longer than 32 characters cut to 32 rather than refused, and the save control calling back. Four tests. What it does not prove: that `Model.setDisplayName` reaches the core and the other devices, or that the name shows where the note says - those need a phone) | compile |

## What the emulator job proves

`android-emulator.yml` runs nightly - hours late, see the note above - and by hand. It builds the x86_64 core, starts a real server, and runs
`MentionImeTest.kt` (the composer's mention rules through a device's real text input, on a plain field rather than
the chat screen), `CoreDeviceTest.kt` (the core on a real device, twice over: sign up against the real server, send
into the note-to-self chat and wait for the message to come back stored; and two accounts with a core each, where the
second one opens the conversation and sends first, so the first has to fetch a bundle, open a prekey session and
decrypt what arrives) and `AppFlowTest.kt` (the app's own screens: sign up, the recovery gate, the note to self, type,
send, and the message on the screen). A green run means they executed: the job fails if the emulator does not finish
booting, if no report is produced, if the report shows zero tests, or if any test fails. A failure also dumps the
app's own crash file and the log around it, because "no compose hierarchies found in the app" cost two runs before
the failure message said the activity was STARTED behind a permission dialog. The run for f3a3387 was green, and its
guard fails on a missing report, on zero tests, and on any failure, so a green run is one where the tests ran. Since
then `PinScreenTest` also carries `theSwitchInsideTheSheetSitsInsideTheWindow`, which taps nothing and measures where
the pin switch says it is against the window it is in - a measurement, not a pass for the cell, which stays
harness-blocked.

## Notifications on the web

Two different things, and the table's one cell covers both. Web Push (the "When the app is closed" switch) sends a
content-free nudge through a push service and the service worker draws a generic "New message"; `server/test/webpush.test.ts`
proves the encryption of that nudge and nothing here drives a real push service. The alert a background tab draws for
a message in a chat that is not open is the other one: this browser shows it from state the device already holds, so it
carries the sender and the message, and `web/e2e/notify.mjs` drives it - the title, the body, the tag, the click that
opens the conversation, the "New message only" setting, the silence while the tab is in front of the person, and the
silence when the switch is off. The harness stands in for two things: headless Chromium has no notifier to draw a
bubble, and no way to send a page behind another window, so it replaces `Notification` with one that records the
request and reports `document.visibilityState` as hidden. The bubble itself was not looked at, which is why the cell
says run with the look unverified.

## What "run" means for the web

`web/e2e/chat.mjs` drives two real browsers against the real Bun server and the built site: create
two accounts, open a chat, send, receive, reply, edit, delete, compare safety numbers, pin, mute,
archive, send a picture, set a profile picture, make a group and remove someone from it, and reload
with keys intact. It runs in CI's `web` job and here by hand. Rows it does not touch say compile,
because a unit test is not the same as the flow working.

## What "run" means for the desktop

The desktop client was driven here under Xvfb against a real server: sign up, the recovery phrase
gate, opening a chat, sending, receiving, and the read marker appearing when the other side read the
message. Safety numbers were driven from the shield in the chat header: a real device number, grouped in
fives, against a second account. Pin, mute and archive were driven in the chat header: the three labels follow the chat's state and
an archived chat leaves the list. The typing indicator was driven too: with the other side typing in a browser, the desktop shows
"sam is typing" above the composer, in three frames taken four seconds apart. Reply, edit and delete were driven too: selecting a message shows its actions, a reply shows the quoted message above the answer, an edit rewrites the message and marks it edited, a delete leaves the deleted tombstone. Each was looked at in a screenshot of its own.
Delete is not a local hide. The client marks your copy deleted at once and sends a
delete to the other person and to your other devices, so their copy becomes the same tombstone; if they
are offline it goes when the connection is back. Nothing in the client restores a deleted message, and
there is no confirm step, so on the clients without an undo a mistap is final. The web client holds the
delete for five seconds with an undo beside it, and the e2e drives both the undo and the delete that
follows it; the desktop does the same in its composer strip, driven here under Xvfb: the bar appears,
undo keeps the message, and letting the hold run out leaves the tombstone. Android has the same five
second hold in `Model.delete`, driven on the emulator by `AppFlowTest`. iOS deletes on the tap until the hold is
built there. The server keeps the encrypted envelope it already
stored: deleted means the clients no longer show it, not that every stored copy is gone. The peer side
of that is read from the code, not watched on a second screen.
 Not every row in the table was driven that way, which is why the other cells say compile.

## Gaps this table found

- **Display name**: the row said compile on all four, and there was no display name anywhere - not in the
  core, not in any client. Built since: the core carries it to every chat the way the profile picture
  travels, and all four clients have the field in settings and the name in the chat list and the chat
  header, with the username kept visible beside it as the identity. Web and desktop were driven against a
  real server with two accounts; Android is harness now - `ProfileFieldsTest` drives the field and its save control on the JVM - and iOS is compile and unit-test only.
- **Search in a chat on the web**: said compile and the web chat has no search control at all. The
  search the web does have is the user search when starting a chat, which is a different thing. The
  desktop, Android and iOS all have a search button in the chat.

- **Mentions**: the row said compile everywhere. The web client highlights your own name in a group
  message, which is display, not a way to mention anybody; no client has a mention picker. Web is now
  receive only and the other three are absent.
- **Safety numbers on the desktop**: said compile, and the desktop only showed a notice when a number
  changed - there was no screen showing the numbers to compare. Built since: a shield in the chat header
  opens the numbers for the open direct chat, one line per device, grouped in fives. Driven here under
  Xvfb against a real second account.

- **Small groups on the desktop**: said compile. Built and driven: the new chat dialog offers "make a group", the
  group takes a name and a comma-separated member list, and the group then works - a message sent from the
  desktop arrived live in a browser member's open group, with the typing indicator running. Removing a member
  works too: the owner's member list offers a remove control per person, and the removed member left the list.
  The removed member's own client was not open during that step, so the far side of a removal was not watched
  here - the browser suite covers that path.
- **Notifications on the desktop**: said compile. Driven: with the window showing "nadia (you)", a message from
  sam logged `notification: chat=5 message=1 title="sam" body="did the notification ask?"` and a bubble carrying
  exactly that title and body appeared in the corner of the screen, while the app stayed on the wrong conversation
  and the row in the list picked up the preview and the badge. The bubble was drawn by the machine's own notifier
  rather than by the app, so the cell says run with the look unverified: how it is styled, where a real desktop
  puts it, and whether clicking it opens the conversation all need a person with a session on a real desktop.
- **Theme, shape and accent on the desktop**: said compile. Driven: choosing light turned the whole window light -
  the chat list, the header and the message pane, with the dialog closed to be sure the light was the window and
  not just the panel; the pill shape rounded the panel, its buttons and the message box; choosing an accent swatch
  moved the mark to that swatch and tinted the window with it; and a custom hex colour took effect too, which the
  search field's focus ring showed in that colour. The field rejects anything that is not six digits with "use six
  hex digits" in red beside it.
- **Password recovery**: said compile everywhere. The browser has it and it works: a throwaway account was made,
  its 12 words read from the word list on the screen (never printed, never typed by hand), the session signed out,
  "Forgot your password? Use your recovery phrase" used with those words and a new password, and the account signed
  back in. The harness that does this is checked in as `web/e2e/recover.mjs` and runs under CI beside the chat
  suite: it generates the phrase itself, so no real account's phrase passes through anything, and it also asserts
  that the new password is the one that works afterwards. The desktop was driven the same way: a throwaway account
  made in the harness, its words typed into "recover account" from the file the harness wrote (never through a
  shell command's text), and the recovered account signed in. The browser also refuses a
  wrong phrase with "That is not a valid recovery phrase. Check the 12 words." - seen when the harness first read
  the panel's labels along with the words.
- **Search in a chat on Android**: the cell said compile. The sheet is there and its results now carry who said it,
  when, and the marked word, the same three things as the browser and the desktop, and `SearchLogicTest` drives the
  marking and the window around a match through Robolectric in CI - so the cell reads harness. It has not been seen
  on a phone. The iOS client had search behind a magnifier already, but its results were plain message cells: no
  time and no marked word. They now say who and when, and mark the word that matched, in the accent colour, through
  a `SearchText` helper with an XCTest that mirrors SearchLogicTest case for case. The v0.11.0 release's own iOS job
  ran that XCTest on a simulator and passed, with the zero-test guard requiring a positive executed count - so the
  cell reads harness. The whole scene runs on a simulator now too (`SearchRowUITests`, run 53188930290). It has not
  been seen on a phone.
- **Search in a chat**: both clients have it now. The desktop's magnifier opens "search saved messages"; the
  browser's does the same and each result says who said it, when, and marks the word that matched. Driven in a
  browser: with one conversation holding the message "the notification is here", searching `notification` returned
  that one result with the word marked and the time beside it. The browser searches what this device has stored,
  which for a fresh sign-in is nothing until messages arrive - a new device has no history to search.
- **Profile pictures on the desktop**: setting one is driven. The settings panel has the chooser, and now also a
  path field beside it, because the chooser needs a portal that a bare desktop does not have. Driven through the
  path: the picture appeared beside "choose a picture", in the chat header and beside the name in the footer.
  Receiving works too: a picture set in a browser
  arrived on the desktop and is drawn beside the person's name in the conversation header. Setting one from the
  desktop needs the file chooser, which is not something this sandbox can drive, so the cell says receive only.
  The chat list row leads with that picture too, and keeps the chat-type icon when there is none - and a group row
  keeps its members icon, because that is the only thing in the row that says it is a group. A picture in the last
  message keeps its 32 pixel square, now at the end of the row where the browser puts it, so the face and the
  picture it sent do not compete for the same corner.
- **Pictures on the desktop**: the desktop draws a picture it receives, driven here from a browser account, and it
  sends one too. The attach button used to open only a portal file dialog, which on a desktop without a portal
  opens nothing at all - the click did nothing and said nothing. It now opens a small card: "drop a file on the
  window, or choose one", a path field, a chooser button and send. Driven through the card's path field: the
  picture went out, came back from the server and drew in the chat, and the chat list row took it as its
  thumbnail. The drop and the chooser are the same message once a path is in hand, so they share that path; the
  chooser itself still cannot be opened here, because there is no portal to open it.
- **Pictures on iOS**: said receive only. The composer now has a picture button: the system photo picker on iOS 14
  and later, the older picker below that, sending with whatever words are in the composer. The rules that need no
  camera roll - when the button is offered, which picker this version has, what caption travels - are a `PictureSend`
  helper with an XCTest. The picker itself and the send stay unproven here: there is no simulator to drive by hand
  and no camera roll in CI, so the cell is compile until the XCTest has run, and the picker is the part that stays
  unproven with the reason beside it.
- **Profile pictures on iOS**: said receive only. Settings has a "Profile picture" section now: choose a picture or
  remove it, through the same picker as a chat picture, sealed to every chat the way a message is. Compile until a
  run builds it and the picker is exercised; the picker itself needs a photo library, which CI has not got. The client draws a received picture and a received avatar
  (`picture(messageId:)`, `avatar(username:)`), which is why the cells looked plausible. They now say
  receive only.
- **Pin, mute and archive on the desktop**: the cell said compile, and that was wrong - the desktop drew a
  pin marker but never called `set_chat_flags`, so there was no control at all. Built since: three buttons
  in the chat header that follow the chat's state (pin/unpin, mute/unmute, archive/unarchive) and call the
  function that was already there. Driven here under Xvfb: the labels flip and the archived chat leaves the
  list with "show archived" in its place.

- **Typing indicator on iOS**: absent on the first pass, built since (sent as you type, shown above the
  composer, cleared after five seconds). Compile-only like every other iOS cell.
- **Blocking a person**: the core has `block`, `unblock` and `blocked`, the server has
  `/api/users/:name/block`, and the desktop and Android clients both call them. The web client had no
  block control at all and iOS does not call the function. Web is closed: a block button in the
  profile panel, a notice and a disabled composer in a blocked chat, the blocked list read back from
  the server, and `web/e2e/chat.mjs` drives block and unblock end to end. iOS now has the same three
  pieces in code - a block switch on the chat details screen for direct chats, and a blocked chat whose
  composer is off and reads "you blocked <name>" - but it is compile-only: the iOS build is green and
  nobody has watched the flow on a device.


## Untested on every client, and why

- **Windows desktop**: it compiles on a Windows runner in CI (the `windows` job builds the client and
  runs the platform tests) and nothing has ever been run there, so it is compile-only on Windows.
- **macOS desktop**: the code has macOS branches for the same four things and no CI job has ever
  compiled it. Unknown, not working.
- **Firefox and Safari**: only Chrome has been driven.
- **Trying it on a phone**: `docs/android-test.md` is the list to hand to someone with the APK - five things, in the
  order that would break first, and what to write down when one does.
- **Android and iOS on a device**: neither has run on hardware; the two `render` cells are the only
  pictures of either client drawing anything.
- **Real Web Push delivery** through a browser push service: the encryption and VAPID signing are
  tested against the RFC vector, the delivery itself is not.

- **Block on the desktop**: the row said compile and the desktop could only *unblock* - settings listed blocked
  people with an unblock button, and nothing anywhere blocked anyone. A block control now sits in the chat header
  beside the safety numbers, and it is driven: blocking sam removed the control from the header and put him in the
  settings list under "Blocked" with an unblock beside him.
- **The chat header's toggle labels moved their neighbours**: "pin" and "unpin" are different widths, so toggling
  one shifted every control after it - a person reaching for unpin could get the thing next to it, and my clicks
  kept landing on pin. The controls now have one fixed width, the width of the longest label, and the header still
  fits at 760 pixels wide.
