Kokogram 0.12.11 makes muting a chat actually silence it, and fixes updating from inside the app on the phone and the
desktop.

What is new:

- Muting a chat silences it. The app raised a notification for every message in a chat that was not on screen without
  asking whether the chat was muted, so the switch changed an icon and nothing else - on the phone and on the desktop. The
  decision is made once, in the shared core, so a muted chat is quiet everywhere. It still keeps its unread count.
- Updating from inside the app can find the file it needs, on Android and on the desktop. Both looked for names no release
  contains, so the Android app could never install a new version and the desktop quietly fell back to a link. Both read the
  name from the release's own file list now, and check the checksum published beside it.
- The Android update bar is in Settings, beside the switch that turns update checks on, rather than across the top of the
  chat list. A failed update says what happened and offers "retry" only when retrying can change the answer.

What was and was not run, per client:

- Core and Android: the Rust core's 61 unit tests are green, including `a_muted_chat_makes_no_sound`, which raises a
  message on a muted chat and asserts no notification comes out and then on an unmuted one and asserts it does; with the
  guard removed that assertion fails. The Android JVM suite is 100 tests green, including the updater's file lookup read
  from a release-shaped checksum file.
- The updater's rule was checked against v0.12.10's published file list and the file itself: the name it picks is the one
  that is there, and the sha256 it reads is the sha256 of those bytes. Nobody has yet installed an update from inside the
  app on a device, so that last step is untried.
- Desktop: compiles, and its update tests (10) pass, including the release-shaped fixture.
- iOS: unbuilt. The macOS runner that builds the iPhone app has not been handed out, so nothing added to the iOS app since
  0.12.7 has been compiled anywhere. Every note in this release that mentions iOS means that.
