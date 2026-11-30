Kokogram 0.8.1 is a maintenance release focused on safe Android updates and a calmer web chat header.

What is new:

- Android release artifacts are signed with the repository's encrypted production key and verified in CI. The application ID remains `app.kokogram`, and release version codes increase so future APKs update in place.
- The web chat header keeps Pin, Mute, Members and Archive behind one compact three-dot actions menu.
- The server container remains available from GHCR as `ghcr.io/74mdi/kokogram-server:edge`.

Upgrade note: the 0.8.0 Android APK was published with a debug key before production signing was configured. Android cannot replace an APK signed by a different key, so that one transition requires uninstalling 0.8.0 once. From 0.8.1 onward, signed releases update in place.

What was and was not run: Rust check, clippy and unit tests pass. Bun-backed end-to-end tests still need Bun in the environment; Android, iOS and Docker runtime flows need device or host verification. The iOS package is unsigned and iOS updates remain distribution-managed.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned iOS 12 IPA and SHA256SUMS. The server is available as a GHCR image or through https://kokogram.pages.dev/install.sh.
