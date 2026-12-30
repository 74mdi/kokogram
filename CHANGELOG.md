# Changelog

All notable changes to Kokogram are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
uses [semantic versioning](https://semver.org/).

## [0.12.45] - 2026-12-30

- The web client draws the three privacy switches with the desktop's states and sentences, and its engine no longer sends
  typing frames or read receipts the account has turned off. The web build and its 92 tests run here for the first time;
  a browser screenshot of the card is still owed.

## [0.12.44] - 2026-12-30

- The delete-account and change-password cards stay up until the server answers, and a failure says so in the card. Signing
  out and saving a picture report a failure in a notice that stays. Nothing left in the desktop client reports a failure
  through a notice that closes itself.

## [0.12.43] - 2026-12-30

- A notice with a card open sits in the strip beside the card, wrapped to that width, and is drawn above the card, so the
  sentence is readable instead of running under it. 0.12.42's top-left move was not enough: the card still covered its end.

## [0.12.42] - 2026-12-30

- A notice is drawn where an open card cannot cover it, and the start-with-computer failure is said in words rather than as
  the system's error number. Both were found on the published 0.12.41, whose notice read "start wi ... (os error 21)".

## [0.12.41] - 2026-12-30

- A notice that says something did not happen stays until it is dismissed. The self-closing notice is for confirmations;
  a failure that closed itself left an action that did not take effect with no word about why.

## [0.12.40] - 2026-12-30

- Revoking a device reloads the list after the server answers, instead of at the same moment, so the card cannot show a
  device that was just revoked or hide one it refused to revoke. A revoke that did not happen says so in the card.

## [0.12.39] - 2026-12-30

- A message the core refused keeps its reason above the composer, where the words are, instead of in a notice that closes
  itself: "that message was not sent: <reason>", with the transport detail kept in the log.

## [0.12.38] - 2026-12-30

- The privacy switches open at the device's own starting point, all off, instead of the old all-on defaults, and the
  sentence that says the account could not be asked is drawn above them. 0.12.37 stopped the sending; this stops the
  switches claiming otherwise.

## [0.12.37] - 2026-12-30

- The privacy switches were drawn from the client's in-memory values, which after a failed read are the defaults, all on:
  a device started with no server showed every switch on for an account that had some off, and sent typing indicators and
  read receipts the account had turned off. The defaults are all off until the account's settings are known, and the card
  says "could not ask the server which settings this account has" with a way to try again.

## [0.12.36] - 2026-12-30

- Linked devices drew a failed ask as an empty list. Settings asked the server for the account's devices, got a failure and
  drew nothing, so an account with two devices on it looked like an account with none - the one card that could show
  someone a device they did not recognise said there was nothing to see. It now keeps the list that last arrived and says
  "could not ask the server which devices are linked: <reason>" with "try again", and a first ask still in flight says it
  is asking rather than showing an empty card.
- Proven on the published AppImage with the server stopped: the card keeps both devices and adds the sentence, where the
  previous build showed the heading alone.

## [0.12.35] - 2026-12-30

- A picture's refusal is drawn under the picture row instead of at the end of the card, where the frame of the
  published 0.12.34 showed it was off the bottom of the view.

## [0.12.34] - 2026-12-30

- A picture the account did not take keeps its answer under the picture row instead of in a notice that closes
  itself. The published binary of this build drew that sentence at the end of the card, which 0.12.35 fixed.

## [0.12.33] - 2026-12-30

- The blocked list's failure crosses the ffi boundary, so Android, iOS and the web client say they could not ask
  instead of answering.
- A privacy switch that did not take goes back to the account's value and says why beside the switches, and an appearance
  change the account did not take says it is on this device only.

## [0.12.32] - 2026-12-30

- The blocked card says it is asking while the ask is in the air, and the reason no longer pushes "try again"
  off the card. Both faults were found on 0.12.31 after it shipped.

## [0.12.31] - 2026-12-30

- Settings' Blocked card says "could not ask the server who is blocked" with a way to try again, and says
  "nobody blocked" only when the server answered and the answer was empty.

## [0.12.30] - 2026-12-30

- A refused picture names the formats that work, backed by a test that decodes each one, and the attach card
  keeps the caption until the core has the message.
- The marker helper refuses a frame whose composer field did not change, because two earlier marker frames were
  byte-identical across runs with different marker text.

## [0.12.29] - 2026-12-30

- The composer's top corners square off under the mention row.
- A cut takes a lock: a second cut stops instead of racing the first, and a lock left by a killed cut is taken over.

## [0.12.28] - 2026-12-29

- Pin, mute and archive say when the server refused, where they were pressed, with a way through.

## [0.12.27] - 2026-12-29

- A block the server refuses no longer disappears. The client asked the server, threw the answer away and re-read the
  blocked list, so a refusal changed nothing on screen: someone could believe a person was blocked while every message from
  them still arrived. The chat now says "alice is not blocked: the server could not be reached" where the block was asked,
  with a control that carries the decision through once the server is back, and the same sentence appears in Settings above
  the blocked list, where the row that did not appear would have been. An unblock that fails says "alice is still blocked".
- The sentence is in the person's terms. Transport detail - the URL, "Connection refused (os error 111)" - goes to the
  log; the kinds that carry machine detail are said as "the server could not be reached", "the client was busy",
  "something went wrong on this device", and a real server refusal keeps the server's own words. Three unit tests pin it,
  one of which fails if a URL appears in the sentence.

## [0.12.26] - 2026-12-29

- The members card keeps the name you typed when it refuses. It used to clear the add field on submit, so a refusal came
  back with nothing to correct and the name had to be typed again; the group card already kept its fields, and this one
  now does too. The field clears when the member is added.
- 0.12.25 was tagged and its release run failed: `Cargo.toml` said 0.12.25 while `Cargo.lock` still said 0.12.24, and
  every build job runs `cargo build --locked`, so the lock check failed before compiling anything (android, linux and the
  iOS core alike), and publish then found no artifacts to download. The version bump was committed without a build to
  refresh the lock. This release is cut only after `cargo build --locked -p kokogram-client` passes locally. 0.12.25
  stays where it is, unreleased.

## [0.12.25] - 2026-12-29

- A removal that fails says what that means, not "alice was not removed: not found". When the server answers that the
  person is not in the group, the card says "alice is not in this group", and "that person is not in this group" when no
  name was typed. Any other refusal keeps the server's own sentence, with the name in front of it. Three unit tests pin
  the three cases.
- 0.12.24 was tagged and its release run was cancelled before it published: the removal sentence in it was a double
  negative around a database word. The tag stays where it is, unreleased; this release carries the same group-card work
  with the sentence fixed.

## [0.12.24] - 2026-12-29

- A group that cannot be made keeps its own card, with the member list still in it. On 0.12.23 the new-group card closed
  before the server answered, so the refusal was handled by the new-chat card: a person who asked for a group was left
  looking at a username field holding their group's name and a sentence about messaging somebody, with the members gone.
  The group card now stays up until the group exists, and a refusal comes back into it with the name and the members
  still there.
- The sentence fits the card. A member who cannot be added is refused with their name and what was happening - "alice
  cannot be added to this group: one of you has blocked the other" - rather than the message refusal "you cannot message
  this person", which says the wrong thing about an add. The server still does not say which of the two blocked the other.
- Adding or removing a member no longer reports through a toast. A toast expired and left the members card looking as if
  the change had gone through; the reason now sits under the card's field, and a removal that fails says so by name
  ("alice was not removed: not found") instead of leaving the server's bare words.
- A click beside the card and Esc leave the new-group and members cards alone while they hold a refusal, as the new-chat
  card already did. The card's own close control still closes it.

## [0.12.23] - 2026-12-29

- A chat that could not be made keeps its card. On 0.12.22 the new-chat card closed before the server answered, and a
  refusal came back as a toast that expired in four seconds, leaving the composer live in whichever chat was already open
  - usually the person's own notes-to-self chat, since that is where the app lands after signing in. The next message they
  wrote went there and was drawn as delivered while they believed they were writing to somebody else. The card now stays
  up until the chat exists, comes back with the name still in the field and the reason under it, and is modal, so the
  composer behind it belongs to nobody while it is up. A click beside it and Esc do not close it while it is holding a
  refusal - the card's own close control does - so a stray click cannot take away the only explanation the person was
  given. A retry after the block is lifted opens the chat and clears the card.

## [0.12.22] - 2026-12-29

- A revoked session keeps its row and the reason it was revoked, so the desktop can say "this device was signed out because
  the account was recovered on another device" instead of "invalid or revoked token". Every path that reads devices refuses
  the revoked row: authentication, device lookup, the device list, the mailbox, both bundle queries and envelope targeting.
- The desktop draws the block in a blocked conversation - the sentence and an unblock link - and loads the blocked list
  when a session comes up, so a restart no longer produces a chat that looks ordinary and offers to block again. A blocked
  conversation has no field to type in.
- Signing out on the desktop asks first, in words rather than two glyphs ("Cancel" and "Sign out and forget"), and says
  what it costs. Tooltips are not drawn while a dialog is up.
- The desktop window never opens wider than the screen and keeps a 720x520 minimum. Linux/X11 only.
- The recovery test's "restores access, not lost message history" zero is anchored on both sides and was watched failing.

## [0.12.21] - 2026-12-29

- The desktop's toast now draws. `Event::Connected` cleared the notice field, and that event fired on every rebuild of the
  event subscription, which was nearly every view: 1012 times in a 35 second drive. A refusal was set and erased before a
  single frame could show it. The subscription is now keyed by the core's identity so it is built once, and a connection
  event no longer touches a notice.
- The toast sits above the composer instead of on top of the message field a person is about to type into.

## [0.12.20] - 2026-12-29

- A blocked sender is told "you cannot message this person" instead of "forbidden". The server does not distinguish who
  blocked whom, and the message does not pretend to.
- `docs/claims.md` covers the sentences that had none: what is stored for the look, the desktop's start-with-the-computer
  switch, and the phone's connection words, each with what would show it false and whether that has been run.

## [0.12.19] - 2026-12-29

- The desktop's foreground chat follows the window's focus. It used to tell the core which chat was open once and never
  again, so that chat stayed "being looked at" for the life of the process: its messages were marked read with a receipt to
  the sender while the window was in the background, and no notification was raised for them.

## [0.12.18] - 2026-12-29

- A server address that cannot be understood is answered in words a person can act on, instead of the URL library's parse
  error ("Bad URL: failed to parse URL: InvalidPort") at the one moment they have most likely mistyped something.
- Signing out of the browser asks first and names the loss: this browser forgets its keys and every message it holds, and
  the server does not have them. It used to do that on one click.
- `docs/claims.md` lists the sentences the app says about itself with the check behind each one, and names the ones nobody
  has driven.

## [0.12.17] - 2026-12-29

- The desktop says once, above the chats, that the account has another device and that messages sent to it are not copied
  here. It is the same rule and the same words as the web, Android and iOS clients, kept per account on the machine, and
  silent when the server cannot be asked. 0.12.16's notes wrongly said the desktop inherited this from the web client; it
  is a client of its own, and this is that line written there.

## [0.12.16] - 2026-12-29

- A new device says once that the account has another device, and that messages sent to it are not copied here. Undelivered
  mail is kept for a window and then swept, and nothing told a person arriving on a new device that it had ever been there.
  The line is dismissible, remembered per account on the device, and silent when the server cannot be asked. The web,
  Android and iOS clients carry the same rule. The desktop, which is a client of its own rather than the web client, does
  not have it yet.
- The phone's chat list draws notices and errors. It had no notice line, so a notice raised at sign-in, or an error from an
  action taken on the list, appeared only inside a chat.

## [0.12.15] - 2026-12-29

- The desktop says "you are offline" instead of calling everyone offline. A grey dot beside every chat and a header chip
  reading "offline" both came from a presence set the core empties when the socket closes, so losing the connection made
  every person in the list look gone. It follows the phone's rule now: with no socket the dot is a warning meaning this
  machine is offline, a dot is drawn only for someone the core says is here, and where nothing is known nothing is drawn.
- The web's title counts an archived chat's unread. The number was the sum of the visible chats, and archived counts were
  never read, so messages waiting in the archive left the title with no number at all. The archive rows carry their own
  counts now, so a number the title includes is never hidden in the list.
- The web applies only the newest unread refresh. Two can be in flight, and whichever finished last used to win even when
  it was the older read, so a count could sit one event behind until the next message.

## [0.12.14] - 2026-12-29

- A message from someone whose encryption key changed is held instead of thrown away, in the browser. The phone, the
  desktop and the iOS app keep such a message until the new safety number is accepted; the web acknowledged it, marked it
  processed and showed nothing, so the server deleted its only copy and the safety-number sheet said only that nothing new
  had been sent. The web holds it unacknowledged now - a reload before the decision gets it again - and accepting the new
  number opens it at once. The sheet says what happened.
- No app code changed in this release: the desktop and Android files come from the same source as 0.12.13. The fix is in
  the web client, which browsers get from the site build of main.

## [0.12.13] - 2026-12-29

- A tag run publishes again. 0.12.12's tag run never started: the release workflow calls the iPhone workflow, that
  workflow's packaged-app job now asks to write the release it attaches the IPA to, and a called workflow cannot ask for
  more than its caller allows - the calling job granted nothing, this repository's default token is read-only, and GitHub
  refused the whole run at startup with "workflow file issue". The calling job grants it now. Nothing was published under
  0.12.12; its tag stays where it is and this release ships what it was going to ship.

## [0.12.12] - 2026-12-29

- Muting a chat silences the browser too, decided where the alert is raised rather than in the screen that draws it. The
  web runs its own engine - a TypeScript implementation of the core's design - so 0.12.11's core guard never reached it,
  and the browser was quiet only because the alert screen filtered muted chats itself. The web's engine now raises no
  notification for a muted chat at all. Two tests prove both halves, nothing while muted and the alert back after
  unmuting: the engine's end-to-end suite over the real server, and the browser suite that drives a real background tab.
- A tag publishes as soon as the desktop and Android files are built. The publish job waited for the iPhone job, and that
  job waits for a macOS runner GitHub hands out when it has one, so a release page could sit unpublished for hours with
  every other file ready. The iPhone build now attaches itself to the published release when a runner appears, with the
  checksum file beside it updated to include it and the sentence saying the build is missing taken back out.

## [0.12.11] - 2026-12-29

- Muting a chat actually silences it now. The core raised a notification for every message in a chat that was not on
  screen without asking whether the chat was muted, and Android and the desktop did not check either, so the switch
  changed an icon and nothing else. The core decides it now, so a muted chat is silent on every client at once.
- Updating from inside the app can find the file it needs on Android and on the desktop. Both looked for asset names no
  release contains (`app-release.apk`, `kokogram-x86_64.AppImage`) and both read the name from the release's own file list
  now, with the checksum taken from that same name.
- The Android update bar moved into Settings, beside the switch that turns update checks on, instead of across the top of
  the chat list where it could cover a conversation; a failed update says what happened and offers "retry" only when
  retrying can change the answer.

## [0.12.10] - 2026-12-29

- Updating from inside the app can find the file it needs now. It looked for a file called `app-release.apk` and every
  release ships `kokogram-<version>-android-arm64.apk`, so the check failed every time and the app could never install a
  new version itself. The name is read from the release's own file list now, and checked against that release's published
  sha256 - verified against v0.12.10's file list and the file itself, though nobody has yet installed an update from the
  app on a device.
- The update bar no longer sits over your conversations: it is in Settings, beside the switch that turns update checks on.
- A failed update says something you can act on, and offers "retry" only when trying again can change the answer.
- iOS: the connection line under your name follows the socket instead of keeping whatever it said when the screen was
  built, the app returns to the sign-in screen when the session ends instead of showing a chat list with nothing behind
  it, and a changed safety number or a message that could not be decrypted is now announced from the chat list rather than
  only inside the one chat that happened to be open.

## [0.12.9] - 2026-12-29

- The chat list is ordered by activity: the note to yourself first, then pinned chats, then the chat that moved most
  recently. It was in the order the chats were created, so the conversation you had just used sat wherever it had been
  made. The server now keeps a chat's last activity (additively - a chat that has never moved reads as it did before), the
  list moves the moment a message is sent or arrives rather than a refetch later, and every client sorts by the same rule.
- A muted chat keeps its unread count, drawn quietly. Muting is about sound, and Android, the desktop and iOS were hiding
  the count entirely, so a chat with messages waiting looked empty.
- "Someone is typing" no longer blinks off while they are still typing: Android cleared the line after three seconds,
  which is exactly the spacing between the frames the other side sends. It stays for five, as it already did elsewhere.
- Archived chats have a way back on both phones. The web and the desktop could show what was archived; Android and iOS
  hid archived chats with no way to see them, so the only control that restored one sat inside the chat that had just
  disappeared from the list.

## [0.12.8] - 2026-12-28

- A message that arrives while the app is off screen is no longer marked read. The read receipt is a claim to the other
  person - "I have seen this" - and the app was making it for messages that arrived with the chat open in the background,
  because the model marks the open chat read on every reload and an arriving message is a reload. The core now knows
  whether the app is on screen and marks nothing read while it is away; Android reports it from `onStart` and `onStop`.
  The web and iOS clients keep the old behaviour until their lifecycles are wired, which is the next step rather than a
  silent change.

## [0.12.7] - 2026-12-28

- The dot in a chat header no longer says the other person is online when it only knows that this phone is connected. It
  drew this device's own connection beside their name, so a direct message with someone whose app was closed read
  "online". It now asks the core for that person's presence, says "you are offline" in words that name whose state it is
  when this phone has no connection, and draws nothing when nothing is known.

## [0.12.6] - 2026-12-28

- The release publishes even when the iOS build cannot be started. `continue-on-error` on that job did not help: GitHub
  reports an unacquired macOS runner as cancelled, and a cancelled job in a dependency fails the job that waits on it
  whatever its own setting says. The publish job now runs regardless and requires the desktop and Android artifacts
  itself, so a missing iOS build is a note on the release rather than a reason not to have one. 0.12.4 and 0.12.5 were
  both tagged and neither published for this reason; their tags stay where they are, and this release carries their fix.

## [0.12.5] - 2026-12-28

- A message the server refuses is kept and says so. It used to disappear: the chat is written before the server has it, so
  a refusal deleted the row after the composer had already cleared, and a banner that goes away was the only sign. The
  phone now shows "sending" while a message is on its way and "not sent - tap to try again" when it was refused, with the
  words still on the screen, and a tap tries again. This is the change 0.12.4 carried; see below.
- 0.12.4's tag did not publish. Its release run could not get a macOS runner for the iOS build ("not acquired by Runner
  of type hosted"), and the publish step waited on it. The tag stays where it is. From this release the iOS build is
  pending-allowed: the release publishes without it and the notes say so from the files that are actually attached, and a
  later run attaches the iOS build to the same tag.

## [0.12.4] - 2026-12-28

- A message the server refuses no longer disappears. The chat is written before the server has it, so a refusal used to
  remove the row while the composer had already cleared: the words were gone and a banner that goes away was the only
  sign anything had happened. The phone now keeps the message and says what is true about it - "sending" while it is on
  its way, "not sent - tap to try again" when the server refused it - and a tap tries again. A refused message is never
  retried on its own, because a refusal that will not change is not something a retry fixes.
- The outbox gains that flag through an additive migration, so an existing install keeps its history.

## [0.12.3] - 2026-12-28

- The Android APK carries the arm64 core only, which is what the phone build has always been. The x86_64 filter for
  the emulator's debug build was declared for every build type, so the published 0.12.2 APK advertised x86_64 while
  carrying no x86_64 core: a device of that kind would have installed it and found nothing to load.

## [0.12.2] - 2026-12-28

- The web client alerts you from a tab you are not looking at: a message in another conversation raises one alert
  with the sender and the message, drawn by the browser from what the device already holds, and tapping it opens
  that conversation. Settings offers "New message only" for anyone who would rather it said nothing, and it stays
  quiet while you are looking at the tab, for muted chats and for the note to self. Driven by `web/e2e/notify.mjs`
  in CI.

## [0.12.1] - 2026-12-18

- The same code as 0.12.0 with the Linux AppImage packaging fixed: the tool that builds it downloads its runtime
  once, and that fetch was refused, so 0.12.0's release run published nothing. The runtime is now fetched with
  retries and handed to the tool. The v0.12.0 tag stays where it is; tags are not moved or deleted.

## [0.12.0] - 2026-12-18

- A group message is sent in as many frames as the server allows. One message is one encrypted copy per member
  device and a frame carries at most twenty, so a group with more devices than that used to be refused whole. The
  server now says the number, the client splits the message to fit, and the message counts as sent only when every
  part is acknowledged. A retried part is not stored twice.
- A send that fails says why and puts your words back in the composer. A message still waiting for the server says
  "sending" beside it, so it cannot pass for one that went.
- Typing notifications no longer spend the connection's frame budget: a busy typist could have the message that
  followed refused because of them.
- The desktop can mention someone in a group: type `@`, and Tab or Enter completes the name. The person mentioned
  sees it highlighted in their own client.
- The iPhone app has a picture button with the system picker and a profile picture screen, and its tests run in CI.
- The server logs every inbound frame with a request id, and the client says where a send stopped.

## [0.11.0] - 2026-12-18

- A search result says who said it, when, and marks the word that matched, on every client: the browser, the
  desktop, Android and iOS. Android and iOS were the two still showing a plain list.
- Search results follow the store while the panel is open: a message that arrives, is edited or is deleted no
  longer leaves a list pointing at something that changed.
- The desktop's attach button opens a card - the drop hint, a path field, a chooser and send - instead of a portal
  file dialog that opens nothing on a desktop without a portal. An empty chooser says what to do instead.
- The iOS tests run on a pull request, not only at a release, and a test run that executes no tests now fails the
  job instead of passing.
- Two tests that pinned a number now assert a shape: the tray menu and the reconnect backoff.

## [0.10.0] - 2026-12-18

- Search in a chat, on the web client, which did not have it: the magnifier in the header searches every message
  this device holds and opens the conversation a result belongs to.
- A search result now says who said it and when, and marks the word that matched, in both clients. Two identical
  lines with no time left a person reading every result to find the one they meant.
- The chat list row leads with the person's picture, and the desktop receives profile pictures.
- The desktop can show a notification, and the app can say what it asked for when the desktop has no notification
  daemon to show it.
- Theme, shape and accent reach the whole desktop window, light included, and a custom hex colour applies.
- Small groups on the desktop: create, message, remove a member. Blocking on the web.
- The password recovery flow is driven by an end-to-end test in CI, with a phrase the test makes itself.

## [0.9.0] - 2026-12-18

- A display name: set it in settings on every client, and the people you chat with see it in the chat list,
  the chat header and their profile views, with your username kept beside it as the identity. It travels
  sealed to every chat the way a profile picture does, including to a device that appears later.
- The chat list shows the newest picture as a small square instead of the word "[image]", on all four clients.
- The web client retries a send the server rate limited instead of leaving it in the outbox unacknowledged.
- The Android build is compiled on every push and pull request, not only by hand.

## [0.8.1] - 2026-11-30

### Changed

- Android release CI now uses an encrypted production keystore, verifies the APK certificate, and keeps the `app.kokogram` package and increasing version-code path required for in-place updates. The already-published 0.8.0 debug APK still needs a one-time uninstall before this signing identity can be installed.
- The web chat header now keeps Pin, Mute, Members and Archive inside one compact actions menu.

### Operations

- The server container is public on GitHub Container Registry and can be pulled as `ghcr.io/74mdi/kokogram-server:edge` or pinned to its published digest.

## [0.8.0] - 2026-11-30

### Changed

- The server now has a published GHCR container workflow (`ghcr.io/74mdi/kokogram-server:edge`), image healthcheck and graceful stop signal; the server README includes a persistent-volume run command.
- Web startup now uses an animated SVG splash, and route/boundary failures offer a custom recovery page plus a copyable diagnostic that excludes message text and keys.
- Images now open in a full-size viewer on web, Android and iOS, with download/save actions; Android uses MediaStore and asks for legacy photo permission only on older devices.
- Desktop images now open in a larger viewer and can be saved through the native file picker.
- Android now downloads and verifies a newer APK automatically when update checks are enabled, shows progress, and waits for an explicit install action before opening Android’s installer and permission screen.
- Native image picking now accepts common BMP, GIF, TIFF, ICO, PNM, QOI and TGA files, while the sealed wire format remains normalized to bounded PNG/JPEG output.
- Received image headers are now checked before caching, so false dimensions and oversized decompression targets do not reach native image viewers.
- Chat rows no longer repeat profile pictures beside every message. The active chat header carries the person’s avatar, while profile/detail surfaces expose presence, encryption context, members and chat controls.
- Desktop and Android message media can use the larger chat width instead of the previous thumbnail-sized cap.
- Android's signed-in home now has a compact profile/status header, message previews and a three-action bottom bar; settings is a full-page surface with back handling, and Ctrl/⌘ N plus Ctrl/⌘ , work when a hardware keyboard is attached.
- Android group messages now highlight an exact mention of the signed-in user, and avatar fallbacks keep profile rows compact when no picture exists.
- Web and native clients now expose the same compact shortcut vocabulary: Ctrl/⌘ N for a new chat, Ctrl/⌘ , for settings, and chat search on Ctrl/⌘ F where that surface exists.
- iOS chat rows now show a last-message preview, unread/muted state and a quiet pinned label without emoji decoration; the account header shows local online state.
- Desktop chat rows now show the last local message, the account avatar when available, and the same new-chat shortcut.
- Web, desktop and iOS group messages highlight an exact current-user mention inside their existing safe renderers; code, links and near-matches remain untouched.
- Web pages and app surfaces now enter with a short fade-and-rise, overlays
  settle into place, the mobile chat drawer eases in, and primary controls give
  a small press response. Large layout properties stay out of the animation
  path, and reduced-motion users keep an instant, stable layout.
- iOS navigation, sheets, alerts and message jumps now follow the system's
  Reduce Motion setting instead of forcing movement.
- Android root-screen changes now use a short cross-fade, while Android's
  animation scale setting still removes the transition when reduced motion is
  enabled.
- Desktop chat navigation now eases the chats panel open and closed, using the
  existing tween driver and keeping the event loop asleep when it settles.

### Fixed

- The server now rejects overlong login passwords and malformed recovery
  verifiers before running expensive password-hash verification, which keeps
  those unauthenticated inputs from consuming unbounded work.
- The web settings color choices no longer use gradient swatches, and keyboard
  focus is visible on the shared form controls.

## [0.7.0] - 2026-11-30
### Added

- Recovery phrase on every client: shown once at sign-up, readable and replaceable in settings, and it signs a lost account back in. It restores access only, never message history.
- A "copied" toast, top-left, closing after 4 seconds, on every client.
- Linux packages: .rpm, AppImage and Flatpak.

### Changed

- The web message composer: the image button is an icon the size of Send, and Send is grey until there is something to send.
- The download page lists the packages above and the server install section.

### Removed

- The plain Linux tar.gz.

## [0.6.0] - 2026-11-30
### Added

- iOS 12 draws pictures under messages and profile pictures beside names (built, never run).
- iOS 12 asks for the voip background mode and wakes about every 10 minutes to reconnect and fetch, so
  alerts are no longer limited to while the app is open. Built, never run on a device; see
  docs/ios-background.md.
- docs/memory.md: the server uses about 32 MB of memory idle (measured once).

### Fixed

- A device that signed in after someone set their profile picture never got it with the Rust core,
  which sent it once per chat. It is sent again when the core first sends to a device it has not
  sent to before.
- Every clippy warning on the current Rust toolchain.

## [0.5.0] - 2026-11-30
### Added

- Desktop and Android send pictures and set a profile picture. Desktop has a picture button next to the
  message box and takes a dropped file, Android a picture button in the composer, and both have a
  profile picture row in settings. The core decodes the file and draws it again (at most 1280 pixels
  and 800 KB, a 128 pixel square for a profile picture), so nothing a camera wrote into the file,
  such as the location, is sent.

### Fixed

- Desktop shows message times in the local time zone instead of UTC.
- A send the server refused with its rate limit (`slow down`) was reported as failed and dropped.
  The web and Rust clients now keep it and send it again after a few seconds.

## [0.4.1] - 2026-11-30

### Fixed

- Desktop and Android showed message times and the Android day label from the wrong unit (seconds
  read as milliseconds): a message from today was dated 21 January 1970. Found by looking at both
  clients on a screen.
- A profile picture beside a name cut the name short in the author column, now the column leaves
  room for it.
- A group message that arrives before its key waits for the key instead of being dropped, and a
  sender lookup the server rate limits is retried instead of losing the message.

### Removed

- An unused date helper in the Android client.

## [0.4.0] - 2026-11-30

### Added

- Desktop and Android draw the pictures people send from the web client, and show profile pictures
  next to names. The client keeps PNG, JPEG and WebP pictures up to 6 MB; anything else still shows
  as its caption. A picture is stored with its message and goes when the message is deleted, and a
  profile picture is replaced or removed by the newer one the sender sends.
- iOS keeps the pictures too (they arrive through the shared core) but does not draw them yet.

## [0.3.0] - 2026-11-30

### Added

- Small groups, up to 8 members. A group message is encrypted once with a sender key (Megolm, in
  `kokogram-crypto`), and the key goes to each member device inside an ordinary sealed message. The
  server stores a group as a chat with members and still sees only ciphertext. The owner adds and
  removes members, and anyone but the owner can leave. The sender rotates the key when a device that
  held it is no longer a recipient.
- Web, desktop and Android can make a group, add and remove members, and leave. iOS can make a group
  but has no member screen yet.

### Fixed

- A 429 from the server's rate limit is retried after a few seconds instead of failing the message.
- Web: a message from a new device is no longer lost when the lookup of its sender is rate limited. It is retried, and a group message that arrives before its key waits for the key.

### Changed

- Clients older than 0.3.0 cannot read a chat list that contains a group. Update them before you
  join one.
- A new app icon and splash on every target: one speech bubble with a dot, monochrome. Rasters
  come from design/tools/appicon.sh. The Android splash is dark on every version, and iOS now has
  a launch screen (without one iOS 12 ran the app letterboxed).

## [0.2.1] - 2026-11-30

### Fixed

- The Linux client in 0.1.0 and 0.2.0 was built on a runner whose glibc is newer than any Debian or
  Ubuntu release (it asked for GLIBC 2.43), so it did not start on a normal machine. It is now built
  on Ubuntu 22.04 and needs glibc 2.35 or newer.
- The .deb now depends on libxkbcommon-x11-0 (the client crashed at start on X11 without it) and
  recommends libnotify-bin (desktop notifications call notify-send).

## [0.2.0] - 2026-11-30

### Added

- Web: picture messages. The picture is scaled to 1280 px, re-encoded (which drops EXIF and
  location), and sealed inside the message like text. The server's per-send cap is now 6 MB
  and the frame limit 8 MB, because a picture is sealed once per device. Desktop, Android and
  iOS show the caption, or "[image]", and do not draw the picture yet.
- Web: profile pictures. Cropped to 128 px and sealed to each chat and to your own devices,
  never visible to the server. Set or remove it in Settings.

### Changed

- Desktop, Android and iOS (through the shared client core) now skip an envelope whose kind they
  do not know instead of showing "could not be decrypted", so a newer client can add kinds.

## [0.1.0] - 2026-11-30

### Added

- A blind-mailbox server on Bun: ciphertext per device until acknowledged, deleted
  after 30 days. Web Push (RFC 8291 with VAPID) and UnifiedPush.
- End-to-end encryption through one Rust crate, `kokogram-crypto` (vodozemac, Olm),
  used natively, over UniFFI and as WebAssembly.
- Clients on the chat model: desktop (iced), web (SvelteKit), Android (Compose) and
  iOS 12 (UIKit). The note to yourself, direct messages, replies, edits, deletes,
  safety numbers, pin, mute and archive.
- One install script for the server: a systemd service on Debian, or a portable
  run-anywhere mode without root.

### Changed

- Started from the koko v4.3.1 tree with a fresh history. Servers, channels, roles and
  invites are gone. See docs/decisions.md.
