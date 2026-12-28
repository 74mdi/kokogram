Kokogram 0.12.3 is a small fix to the Android package, and it says more about what has been run on a phone.

What is new:

- The Android APK now carries the arm64 core only. The phone build was always arm64, but the filter that adds the
  emulator's x86_64 build was declared for every build type, so the 0.12.2 APK told an x86_64 device it could install
  while carrying no x86_64 core to load. If you installed 0.12.2 on an x86_64 device, this is the release to take.
- The Android device tests cover the app's own screens now, not only the core: sign up, the recovery gate, the note to
  self, send, edit through the message menu, and delete through the five second hold with its undo strip. That runs in
  the emulator job, which executes six instrumentation tests.

What was and was not run, per client:

- Web: the background-tab notification from 0.12.2 is driven by `web/e2e/notify.mjs` against a real server with three
  accounts. What it cannot show is the bubble itself: headless Chromium has no notifier, so the harness replaces
  `Notification` with one that records the request. The bubble was not looked at.
- Desktop: unchanged. The group send, the mention picker, the failed-send path and the received mention were driven
  against a real server on two accounts.
- Android: the emulator job's six instrumentation tests, none failing - the app's screens, the core on a device with a
  first message from another account, and the composer's mention rules through a real text input. The screens test
  hosts the app's own composables rather than launching the activity, because the activity stayed behind the
  notification permission dialog where the test could not see it; `docs/decisions.md` says so.
- iOS: built and tested on a simulator in CI. Not run on a phone.

One thing worth knowing when you sign in somewhere new: a device only sees what was sent after it existed. Every
device has its own keys and a message is sealed to the devices that were there when it was sent, so a second device
starts with empty conversations. That is the encryption working, not a failed sync.

Upgrade note: signed with the same production Android key as 0.12.2, so it updates in place.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned
iOS app, and a SHA256SUMS over exactly those files.
