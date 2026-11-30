Kokogram 0.4.1 fixes what showed up when 0.4.0 was run on a screen.

What changed:

- Message times were wrong on desktop and Android, and Android dated today's messages 21 January 1970. They are right now. Desktop shows times in UTC.
- A profile picture no longer cuts the name beside it short.
- A group message that arrives before its key waits for the key instead of being lost, and a message that hit the server's rate limit is retried.

What was and was not run: both clients were opened on a rig (desktop under Xfce, Android in an emulator) against a real server, with the web client sending pictures to them. The ordering fix has a unit test. A group between the web client and the Rust client was run once in both directions. iOS was not run.

Files are the same as before: Linux tarball and .deb, an Android app signed with a debug key, an unsigned iOS 12 ipa, and SHA256SUMS. The server is not a download: run https://kokogram.pages.dev/install.sh. Server and web are unchanged from 0.4.0.
