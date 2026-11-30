Kokogram 0.6.0 adds iOS pictures and a background wake for iOS 12, and fixes a missing profile picture on devices that sign in late.

What is new:

- iOS 12 draws pictures under messages and profile pictures beside names.
- iOS 12 wakes in the background about every 10 minutes to fetch messages, so alerts can arrive when the app is closed, up to about 10 minutes late. There is still no push on iOS.
- A device that signs in after someone set their profile picture now gets it with the first message it receives from them (the Rust core, used by desktop and Android, had skipped it).
- The server uses about 32 MB of memory when idle (one measurement, docs/memory.md).

What was and was not run: the picture fix was run through a real server and fails without the fix. Pictures and profile pictures from the Android app were run on an emulator and received by the web client, and UnifiedPush was run as far as the distributor handing the message to the app (a dead app being woken by it is untested). The iOS drawing and the iOS background wake are built in CI and were never run, because no iPhone or simulator is available. The desktop file dialog and drop are still untried.

Files are the same as before: Linux tarball and .deb, an Android app signed with a debug key, an unsigned iOS 12 ipa, and SHA256SUMS. The server is not a download: run https://kokogram.pages.dev/install.sh.
