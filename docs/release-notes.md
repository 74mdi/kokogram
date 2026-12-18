Kokogram 0.10.0 puts search in the browser and makes a search result tell you which one it is.

What is new:

- Search in a chat, in the browser. The magnifier in the header searches every message this device holds, and a
  result opens the conversation it came from. The browser was the one client without it.
- A search result now carries who said it, when they said it, and the word that matched, marked in the accent
  colour you chose. Before, two matching lines looked identical and you had to read every one of them.
- The chat list row leads with the person's face, and the desktop now receives profile pictures.
- The desktop can show a notification for a new message, and when there is no notification daemon to show it, the
  app can say exactly what it asked for and for which message.
- Theme, shape and accent reach the whole desktop window, light theme included, and a custom hex colour applies.
- Small groups on the desktop, and blocking in the browser.
- Password recovery is now covered by an end-to-end test that runs on every change: it makes a throwaway account,
  reads the recovery words from the screen, checks that a wrong phrase is refused, and recovers the account with
  the right one and a new password.

What was and was not run, per client:

- Web: search, recovery, theme and the picture square are driven end to end in a real browser against the real
  server, with real accounts.
- Desktop: search, recovery, notifications, theme and shape were driven against a real server, with screenshots.
  Two things stay compile: sending a picture from the desktop, whose file picker needs a desktop portal this
  machine does not have, and the look of a notification on a real desktop, which has no notification daemon here.
- Android: compiled and unit tested on every push; no emulator here, so those cells say compile. This APK is the
  one to try on a phone, and `docs/android-test.md` is five things to try, in the order that would break first.
- iOS: built in CI on this tag, unsigned as always. Compile and unit tests only.

Upgrade note: signed with the same production Android key as 0.9.0, so it updates in place.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned
iOS app, and a SHA256SUMS over exactly those files.
