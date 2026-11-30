# Clients

Kokogram has five clients. They all talk to the same server and share the same client logic, written once in Rust. This page says what each one can do, and what it can't.

Kokogram is mid-rewrite from koko's servers-and-channels model to a pure chat model: a note to yourself and direct messages, nothing else. The server and the desktop client are done. The web, Android and iOS clients still speak the old API and are being rewritten, so right now they compile (where noted) but do not function against the current server. That changes phase by phase; PROGRESS.md in the repo tracks it honestly.

## Web

Runs in any modern browser, and can be added to the home screen on a phone. You host it yourself. The release workflow does not build or publish the web client, so you build it and put it where you want (see "Build from source"). Still on the old API; the rewrite is queued.

## Desktop (Linux, Windows, macOS)

![Desktop client](/screenshots/desktop-chat.webp)

One program, `kokogram-client`, built with iced, already on the chat model: a chat list with your note to self first, unread badges, pins, mutes and an archive, a conversation pane with replies, edits and deletes, and a settings dialog with appearance, privacy (presence, read receipts, typing), blocked users, linked devices, notifications and account actions. Four themes, accent colors, three shapes. Notifications use what the system has: `notify-send` on Linux, `osascript` on macOS, a PowerShell balloon on Windows. In the appearance settings you can turn notifications off for this computer, hide the sender and text, and start kokogram when you log in.

Packages for Linux (.deb, .rpm, AppImage, Flatpak, Arch PKGBUILDs) and a Windows installer come with each release. The Windows and macOS binaries are built by GitHub, not by me. I have run the Linux one. The Windows and macOS code compiles, and its pure parts are tested, but I haven't watched it run on those systems. There is a tray icon on all three systems: closing the window hides it, a click on the icon brings it back, and "Quit" in the icon's menu exits. Windows and macOS use the `tray-icon` crate. Linux talks to the StatusNotifierItem tray service directly (KDE has one, GNOME needs the AppIndicator extension), and if no tray is available closing the window quits. I have only seen the tray build, never run on a real desktop panel. While a saved session is still loading, the window shows a small "restoring your session" screen instead of flashing the sign-in form. There is no timed splash.

## Android

![Android chat](/screenshots/android-chat.webp)

A native app (Kotlin and Compose) on top of the same Rust core. Android 8 and up. It keeps a small foreground service open so messages arrive without Google services. If you run a UnifiedPush distributor you can use that too. There is no Firebase and no Google dependency.

Still on the old API; the rewrite to the chat model is queued. You can install the APK from the release page. It is built by GitHub. The memory goals (service under 50 MB, interface under 120 MB) are not verified. The emulator I used can't give a fair number.

## iPhone and iPad

A UIKit app on the same Rust core, built by GitHub on a macOS runner. The release has an `.ipa` that is **not signed**. That means a stock iPhone will refuse it. You can install it with TrollStore, on a jailbroken phone, or by signing it yourself with a sideloading tool such as Sideloadly or AltStore. Apple's own sign-up and fees apply if you go that route.

Still on the old API; the rewrite to the chat model is queued. And nobody has run this app. It compiles in CI and that is all I can say. It needs iOS 13 or newer, because the generated Rust bindings use Swift concurrency.

iOS also has no background delivery here. Without Apple's push service (which needs a paid developer account and Apple's servers) an app that is suspended can't hear from your server. Alerts only show while kokogram is running.

## What is the same everywhere

No profiles, no avatars, no nicknames. Your name is your username. Messages are not end-to-end encrypted yet. See Privacy.
