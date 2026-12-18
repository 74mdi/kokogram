Kokogram 0.11.0 makes a search result say which one it is, on every client.

What is new:

- A search result carries who said it, when they said it, and the word that matched, marked in the accent colour.
  The browser and the desktop had the sender and the word; Android and iOS were still a plain list, so both caught
  up. Searching from the browser or the desktop now also keeps up with the conversation: a message that arrives,
  is edited or is deleted while the panel is open no longer leaves a list pointing at something that changed.
- The desktop's picture button opens a small card: drop a file on the window, type a path, or choose one. It used to
  open only a system file dialog, which on a desktop with no portal opens nothing at all - the click did nothing and
  said nothing. If the chooser comes back empty the card says what to do instead.
- The iPhone app's tests run on a pull request now, not only at a release, and a test run that executes no tests
  fails the job rather than passing it.

What was and was not run, per client:

- Web: search and its marked word are driven in a real browser against the real server, and the recovery flow has
  an end-to-end test that runs on every change.
- Desktop: search, its marked word, the picture card and the recovered session were driven against a real server,
  with screenshots. The system chooser itself still cannot be opened here - there is no portal - so the card's
  path field and the drop are what were driven.
- Android: the search result rules are driven by Robolectric in CI; the rest of the Android cells are compile, and
  `docs/android-test.md` is the five things to try on a phone, in the order that would break first.
- iOS: search marks the word and shows the time, with an XCTest over the same cases as the Android test. Built and
  tested on a simulator in CI; not on a phone.

Upgrade note: signed with the same production Android key as 0.10.0, so it updates in place.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned
iOS app, and a SHA256SUMS over exactly those files.
