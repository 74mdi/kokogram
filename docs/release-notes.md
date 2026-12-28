Kokogram 0.12.2 tells you about a message in a tab you are not looking at, and says a little more about what has
actually been run on a phone.

What is new:

- The browser client raises an alert when a message arrives for a conversation you do not have open and the tab is
  behind another window. The alert names the person and shows what they said, and tapping it opens that
  conversation. It is drawn by your own browser from what the device already holds, so nothing extra is sent
  anywhere - which is why it can carry the words where the closed-app alert cannot.
- Settings has the switch, and beside it a choice: "Who and what" or "New message only". It stays quiet while you
  are looking at the tab (the row, the preview and the count in the title already say it), for a muted chat and for
  the note to self.
- The Android app's device tests now cover the first message from another person, not only a note to self. A note to
  self makes no session at all, so until now nothing had proved on a phone that a message from someone else arrives.
  The emulator job runs two accounts with a core each: the second opens the conversation and sends first, and the
  first has to hold the text within thirty seconds.

What was and was not run, per client:

- Web: the notification above is driven by `web/e2e/notify.mjs` against a real server with three accounts - the
  title, the body, the click that opens the conversation, the setting that hides the text, and the silence in the
  other two cases. What it cannot show is the bubble itself: headless Chromium has no notifier to draw one, so the
  harness replaces `Notification` with one that records the request. The bubble was not looked at.
- Desktop: unchanged from 0.12.1, where the group send, the mention picker, the failed-send path and the received
  mention were driven against a real server on two accounts.
- Android: the emulator job ran five instrumentation tests with none failing, and its report names
  `twoAccountsExchangeAMessageOnTheDevice` as one of them. That is the core on a device, not a tap on a chat row:
  the screen itself is still undriven. `docs/android-test.md` lists the things to try on a phone, in the order that
  would break first.
- iOS: built and tested on a simulator in CI. Not run on a phone.

One thing worth knowing when you sign in somewhere new: a device only sees what was sent after it existed. Every
device has its own keys and a message is sealed to the devices that were there when it was sent, so a second device
starts with empty conversations. That is the encryption working, not a failed sync.

Upgrade note: signed with the same production Android key as 0.12.1, so it updates in place.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned
iOS app, and a SHA256SUMS over exactly those files.
