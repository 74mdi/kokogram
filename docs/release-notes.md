Kokogram 0.9.0 adds a display name and puts pictures in the chat list.

What is new:

- A display name. Set it in settings on any client and the people you chat with see it in the chat list, the
  chat header and their profile views, with your username kept small beside it - the username is the identity,
  the name is what you would like to be called. It is sealed like a message and the server never sees it, and it
  reaches a device that signs in later the same way a profile picture does. Up to 32 characters; leave it empty
  and people see your username again.
- The chat list shows the newest picture as a small rounded square instead of the word "[image]", on all four
  clients. A caption still shows underneath.
- A send the server rate limited is now retried by the web client instead of sitting in the outbox. On a busy
  machine that was the difference between a message going out and not.

What was and was not run, per client:

- Web: display name and the picture square were driven end to end in a browser against the real server, with two
  accounts. Everything in the features table marked run is driven by the browser suite.
- Desktop: display name and the picture square were driven the same way, against a real server and a second
  account, with screenshots. Sending a picture from the desktop is the one thing marked compile: its file picker
  needs a desktop portal, which the machine that drove it did not have, so the button was never exercised.
- Android: compiled and unit tested on every push. Display name and the picture square are not driven here - no
  emulator - so the table marks them compile. This APK is the one to try on a phone.
- iOS: built in CI on this tag, unsigned as always. Compile and unit tests only; the table marks those cells
  compile.

Upgrade note: this release is signed with the same production Android key as 0.8.1, so it updates in place. Only
the 0.8.0 to 0.8.1 step needed an uninstall.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned
iOS 12 IPA and SHA256SUMS. The server is available as a GHCR image or through https://kokogram.pages.dev/install.sh.
