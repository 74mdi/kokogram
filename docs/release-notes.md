Kokogram 0.4.0 draws pictures on desktop and Android. A picture sent from the web client shows under its message, and a profile picture shows next to the name.

What is new:

- Desktop and Android show pictures (PNG, JPEG, WebP, up to 6 MB) and profile pictures.
- A deleted message loses its picture, and a profile picture that is taken back disappears.
- Cached history is kept when you update.

Not in this release: sending a picture or setting a profile picture from desktop or Android (use the web client), and drawing on iOS.

What was and was not run: the Rust core received a picture and a profile picture from the web client through a real server and stored them byte for byte, with unit tests around it. The desktop and Android drawing were built, not looked at on a screen or a device, so a layout bug is possible. iOS has not been touched beyond the shared core. See PROGRESS.md.

Files are the same as before: Linux tarball and .deb, an Android app signed with a debug key, an unsigned iOS 12 ipa, and SHA256SUMS. The server is not a download: run https://kokogram.pages.dev/install.sh. Server and web are unchanged from 0.3.0.
