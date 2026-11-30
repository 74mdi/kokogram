# Build from source

Everything builds from this repository. You need Bun for the server, Rust stable (install with rustup) for the desktop client and the crypto, and Node 22 or newer for the web client.

## Server

The server is Bun and TypeScript, with no dependencies.

```
cd server
bun run src/main.ts
```

Configuration is in the Configuration page. To host it on a machine of your own, see Self-hosting.

## Desktop client (Linux)

```
cargo build --release -p kokogram-client
./target/release/kokogram-client
```

It is an iced app with a software renderer. It needs the usual desktop libraries at run time (X11 or Wayland, and xkbcommon). On first start it asks for a server address, a username and a password. Data lives in `~/.config/kokogram`.

## Web client

```
cd web
npm ci
npm run build        # builds the WASM crypto, then writes static files to web/build
```

The build adds Open Graph and Twitter card tags to each page from `scripts/og-pages.json`, and the share images in `static/og/` are drawn from the same file. After you change a title or description there, run `npm run og` (needs Chrome or Chromium; `CHROME=` picks the binary) and commit the PNGs. If the site moves to another address, change `site` in that file.

Set `PUBLIC_SERVER_URL=https://your-server` before the build to point it at a server on another origin. For development:

```
npm run dev          # http://localhost:5173/app/
```

The dev server proxies `/api`, `/healthz` and `/ws` to a server on `127.0.0.1:8080`, so no CORS setup is needed. Use `KOKOGRAM_DEV_BACKEND=http://127.0.0.1:18080 npm run dev` for another port.

## Tests

```
cargo test --workspace --locked
cd server && bun test && bun run conformance
cd web && npm test && npm run check
```

`npm test` builds the WASM crypto first (`rustup target add wasm32-unknown-unknown` and `cargo install wasm-bindgen-cli --version 0.2.130 --locked`), then runs the unit tests and a test that starts the real server for two encrypted clients. The browser test in `web/e2e/chat.mjs` needs a system Chrome; its header says how to start the server and the built site.

## Android

    cargo install cargo-ndk
    cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release -p kokogram-ffi
    cargo run -p kokogram-ffi --features bindgen --bin uniffi-bindgen -- generate --library target/debug/libkokogram_ffi.so --language kotlin --out-dir android/core-bindings/generated
    cd android && ./gradlew assembleDebug

You need the Android SDK and NDK, and JDK 17. The `android-tests` job in `.github/workflows/ci.yml` runs the unit tests (by hand from the Actions tab). The debug APK is not signed for release.

## iPhone

This needs a Mac. The workflow builds `libkokogram_ffi.a` for `aarch64-apple-ios`, makes the Swift bindings with `uniffi-bindgen`, then runs XcodeGen and `xcodebuild` in `ios/` with code signing off, and zips the app into an unsigned `.ipa`. Read `.github/workflows/build.yml`, the `ios-ipa` job, for the exact steps.
