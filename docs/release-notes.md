Kokogram 0.8.0 is a client and operations release focused on calmer navigation, richer media handling, safer image decoding and recoverable updates.

What is new:

- Images open at full size across web, Android, iOS and desktop, with download or save actions where the platform supports them.
- Chat headers now carry profile context and presence, while message rows stay compact; group mentions are highlighted consistently.
- Web has an animated SVG splash and custom recovery surfaces. Android downloads and verifies newer APKs before asking the user to install them.
- The server has a GHCR container workflow with a healthcheck and persistent-volume instructions.
- Native clients accept common raster inputs, normalize them before encryption, and verify received image dimensions before caching.

What was and was not run: Rust check, clippy and unit tests pass. Bun-backed end-to-end tests still need Bun in the environment; Android, iOS and Docker runtime flows need device or host verification. The iOS package is unsigned and iOS updates remain distribution-managed.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned iOS 12 IPA and SHA256SUMS. The server is available as a GHCR image or through https://kokogram.pages.dev/install.sh.
