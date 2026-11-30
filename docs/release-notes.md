Kokogram 0.3.0 adds small groups: up to 8 people, end-to-end encrypted with sender keys. The server only sees ciphertext and who is in the group.

What is new:

- Make a group on web, desktop, Android and iOS, from the new chat screen ("make a group").
- The owner adds and removes members. Anyone but the owner can leave.
- A 429 from the server's rate limit is now retried instead of failing the message.

Update every client before you join a group: versions older than 0.3.0 cannot read a chat list that contains one. Update the server by running the install script again, since groups need its new database migration.

What was and was not run: the crypto, the server, the Rust client core and the web client have real end-to-end tests with groups, including three Chrome sessions on the web. The desktop and Android group screens were built, not driven by hand, and have not been run on a device. iOS has no member screen yet. A group between a web client and an app client has not been tried. Pictures and profile pictures are still not drawn on desktop, Android and iOS. See PROGRESS.md.

Files are the same as before: Linux tarball and .deb, an Android app signed with a debug key, an unsigned iOS 12 ipa, and SHA256SUMS. The server is not a download: run https://kokogram.pages.dev/install.sh.
