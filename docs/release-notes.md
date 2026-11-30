Kokogram 0.5.0 lets desktop and Android send pictures and set a profile picture.

What is new:

- Desktop: a picture button next to the message box, drop a file on the window, and a profile picture row in settings. Times are in your local time zone now.
- Android: a picture button in the message box and a profile picture row in settings.
- A picture is drawn again before it is sent, at most 1280 pixels and 800 KB, so the location and other details a camera writes into the file are not sent. A profile picture is the middle square at 128 pixels.
- A message the server held back with its rate limit is sent again after a few seconds instead of being lost.

What was and was not run: the Rust core sending a picture, a caption and a profile picture to another Rust client through a real server was run and checked, with unit tests for the picture handling. The desktop file dialog and the drop, and the Android picker, were built but not tried when this was tagged. The test rig has no desktop portal for the dialog. iOS does not send or draw pictures yet.

Files are the same as before: Linux tarball and .deb, an Android app signed with a debug key, an unsigned iOS 12 ipa, and SHA256SUMS. The server is not a download: run https://kokogram.pages.dev/install.sh. Server and web are unchanged from 0.4.1 apart from the retry fix in the web client.
