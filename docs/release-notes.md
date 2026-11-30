Kokogram 0.2.1 fixes the Linux client, which did not start on a normal Linux machine in 0.1.0 and 0.2.0 (glibc too new). It needs glibc 2.35 or newer now, and the .deb pulls in libxkbcommon-x11-0 and recommends libnotify-bin. Everything from 0.2.0 is included: picture messages and profile pictures in the web client.

What is new:

- Web: send a picture in a chat. It is scaled to 1280 px and re-encoded, which drops EXIF and location, then sealed like any message.
- Web: set a profile picture in Settings. It is cropped to 128 px and sent sealed to your chats.
- Every client skips an envelope kind it does not know instead of showing a decrypt error.
- The server accepts up to 6 MB per send (a picture is sealed once per device). Update the server by running the install script again.

Still not built: pictures and profile pictures on desktop, Android and iOS (they show the caption or "[image]"), and small groups.

Files in this release are the same as 0.1.0: Linux tarball and .deb, an Android app signed with a debug key (a real release keystore is for the owner to add later), an unsigned iOS 12 ipa, and SHA256SUMS. The server is not a download: run https://kokogram.pages.dev/install.sh.

What was and was not run: the server, the web client and the crypto have real end-to-end tests, including picture and profile picture delivery in two real Chrome sessions. The Android and iOS apps build in CI and pass their unit checks, but have not been run on a device. Real Web Push delivery has not been seen. See PROGRESS.md.
