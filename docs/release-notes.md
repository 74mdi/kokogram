First public build of Kokogram, a private messenger: end-to-end encrypted direct messages and a note to yourself, a username and password, and a server you host yourself.

What is in this release:

- Linux desktop client (tarball and .deb, x86_64).
- Android app (arm64, Android 8 and up), signed with a debug key (a real release keystore is for the owner to add later), so Android may ask you to allow installs from this source.
- iPhone app for iOS 12, not signed. It needs TrollStore, a jailbreak or a sideloading tool.
- SHA256SUMS for every file.
- The server is not a download: run the install script from https://kokogram.pages.dev/install.sh.

Not built yet: image messages and avatars in the web client, and small groups.

What was and was not run: the server, the web client and the crypto have real end-to-end tests. The Linux client was run. The Android and iOS apps build in CI and pass their unit checks, but have not been run on a device. Real Web Push delivery has not been seen. See PROGRESS.md and https://kokogram.pages.dev/docs/clients.
