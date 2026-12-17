# Clients

Kokogram has four clients. They all talk to the same server and share the same client logic, written once in Rust. This page says what each one can do, and what it can't.

All four clients speak the same end-to-end encrypted chat model: a note to yourself, direct messages, and groups of up to 8 people. Each one is marked below with what was actually run and what was only built.

## Web

![Web client](/screenshots/web-chat.webp)

Runs in any modern browser, and can be added to the home screen on a phone. The site and the web app are static files. You can host them anywhere, or use the copy at kokogram.pages.dev. The crypto runs in the browser as WebAssembly from the same Rust crate the other clients use. The web client can send and show pictures: it scales them to 1280 px and re-encodes them, which drops EXIF and location data. The desktop and Android clients send and draw pictures as well, and iOS has the same code but has only ever been built, never run. A profile picture (Settings, cropped to 128 px) is sent sealed to your chats and shows beside your name in the web client. The desktop and Android clients show it beside the name too. Tested with two real Chrome sessions against the real server, in CI on every push. Other browsers were not driven. Notifications use Web Push, which needs the server's VAPID key and a browser push service. The subscription code is written but a real push delivery has not been seen.

## Desktop (Linux, Windows, macOS)

One program, `kokogram-client`, built with iced, already on the chat model: a chat list with your note to self first, unread badges, pins, mutes and an archive, a conversation pane with replies, edits and deletes, and a settings dialog with appearance, privacy (presence, read receipts, typing), blocked users, linked devices, notifications and account actions. Four themes, accent colors, three shapes. Notifications use what the system has: `notify-send` on Linux, `osascript` on macOS, a PowerShell balloon on Windows. In the appearance settings you can turn notifications off for this computer, hide the sender and text, and start kokogram when you log in.

Each release has a .deb, an .rpm, an AppImage and a Flatpak bundle for x86_64 Linux, plus a plain tar.gz that the download page does not list, all built by GitHub. Only the AppImage was run (it opened the sign-in window on a desktop); the .deb, .rpm and Flatpak steps run only in the release workflow and have not been run yet. What was actually run: the shared client core has end-to-end tests against the real server, and the app builds in CI. Nobody has opened the window on a real desktop yet, so the interface and the tray icon are untested. Windows and macOS have no packages and are not built in CI. The code is shared, but treat those two as unverified. There is a tray icon on all three systems: closing the window hides it, a click brings it back, and "Quit" in its menu exits. Linux talks to the StatusNotifierItem tray service directly (KDE has one, GNOME needs the AppIndicator extension), and if no tray is available closing the window quits. While a saved session is loading, the window shows a small "restoring your session" screen.

## Android

A native app (Kotlin and Compose) on top of the same Rust core. Android 8 and up. It keeps a small foreground service open so messages arrive without Google services. If you run a UnifiedPush distributor you can use that too. There is no Firebase and no Google dependency.

On the chat model, with the same safety numbers, pins, mutes, archive and block screens as the others. The JVM tests pass and CI builds a debug APK, but nobody has run it on a phone or an emulator. UnifiedPush has not been tried with a real distributor. The memory goals (service under 50 MB, interface under 120 MB) are not verified. The emulator I used can't give a fair number.

## iPhone and iPad

A UIKit app on the same Rust core, built by GitHub on a macOS runner. The release has an `.ipa` that is **not signed**. That means a stock iPhone will refuse it. You can install it with TrollStore, on a jailbroken phone, or by signing it yourself with a sideloading tool such as Sideloadly or AltStore. Apple's own sign-up and fees apply if you go that route.

On the chat model. It targets iOS 12. CI builds it on a macOS runner and checks the deployment target, and that is all: it has not been run on a device or a simulator.

iOS also has no background delivery here. Without Apple's push service (which needs a paid developer account and Apple's servers) an app that is suspended can't hear from your server. Alerts only show while kokogram is running.

## What is the same everywhere

No profiles and no nicknames. Your name is your username. Messages are end-to-end encrypted on every client. Keys never leave a device, so a new device starts with no history. See Privacy.
