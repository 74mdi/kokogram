# Android and desktop, side by side

Checked against the Android debug build on a 720x1280 emulator and the desktop client. "Same" means I saw it work on both. "Not yet" means it is missing and I'm not pretending otherwise.

## Same on both

- Sign in and register, restore session on launch.
- Servers, categories, channels, direct messages. Unread badges per channel and per server.
- Chat: date separators, unread divider, replies with a quote chip, edit, delete, join-from-invite buttons, @mentions highlighted, typing line, offline queue that sends when you're back.
- Username colors, admin mark, same palette and the same name-to-color rule (golden vectors tested on both sides).
- Appearance: theme (system, light, dark, amoled, contrast), accent presets plus custom hex, shape (rounded, sharp, pill). Theme, accent and shape sync to the account.
- Server settings: rename, glyph icon, channels, categories, members, invite link.
- Members list: side panel from 840dp, a members button and sheet below that.
- Search: a search icon in the chat bar (Android, open channel, cached messages) and Ctrl+K on desktop.
- Admin flows on a device: make admin, remove admin, and remove from server (with its "really remove" confirm) clicked through on the emulator as the owner.
- Older messages load as you scroll up, 50 at a time, back to the first message (clicked through on the emulator with 150 seeded messages).
- Member info: role, joined, account created, message count.
- New message with user search.
- Paper Mono everywhere, same tokens, generated from one file (`design/tokens.json`).

## Different on purpose

| Thing | Android | Desktop | Why |
| --- | --- | --- | --- |
| Time in the chat | local time | UTC | Phones are read where you are. Desktop showing UTC looks like a bug there and is on the list. |
| Navigation | modal drawer under 600dp, rail and list from 600dp, member panel from 840dp | always the wide layout | Screen size. |
| Message actions | long-press sheet, swipe right to reply | hover buttons | Touch versus mouse. |
| Notifications | made on the device by the foreground service, with a "hide text and sender" switch | desktop notifications | Android has no push provider here: no Google, no FCM. Push is the service plus UnifiedPush. |

## Not yet on Android

- Search across all channels. The search icon searches the open channel, in the messages cached on the phone.
- Skeleton loading rows.
- Presence dots in the list (the member info sheet does show online or offline).

## Not yet on desktop

- Swipe-style quick reply (the hover button does the same job).

## Tests

24 JVM tests, two of them Compose UI tests on Robolectric (icon button label and click, sheet close). They are small. Screens that need the Rust core (chat, lists) are not covered by UI tests, only by hand on the emulator. CI runs them in the ci workflow.

## Seen on a device

- Placeholder rows while a channel's first page loads: with the server paused (SIGSTOP) the empty "quiet" channel showed six grey rows, and they cleared to the empty channel once the server resumed. Emulator only.

## Compact mobile layout

The user asked for no empty space and sharp buttons by default on mobile. Sheets are now only as tall as their content (they were fixed at 92% of the screen, and the redundant check footer is gone, the X closes). Rows, fields and chips are 40dp instead of 48dp, which is below the 48dp touch guideline on purpose; icon buttons are 44dp. The default shape is sharp (radius 5dp), a shape saved on an account still wins. iOS fields and buttons are 40pt high with a 5pt corner and rows are 40pt, compiled in CI only.

## Not verified

- A real TalkBack pass. TalkBack is not on the emulator (no Google services). What I did instead: dumped the accessibility tree with uiautomator on the chat screen. The top bar icon buttons carry descriptions (channels, online state, search this channel, members, appearance) and the send button says "send"; a tap 40px below the clipped bounds still hit the 48dp target. Message rows have no per-row description beyond their text. That is a tree check, not a screen reader session.
- An app-specific baseline profile. It needs a Macrobenchmark module that runs the app on an emulator in CI to record the profile, and I could not measure a startup gain here, so I left it out rather than add an unproven module. The release build already merges the baseline profiles that Compose and the other libraries ship (the merged baseline-prof.txt is in the release build output); only kokogram's own classes are missing from it.
- Predictive back animation.
- UnifiedPush end to end, Doze behaviour.
- Memory and size budgets. The emulator's memory numbers are mostly the emulator itself, so I can't claim the service under 50 MB, the UI under 120 MB, or the APK under 15 MB per ABI from here. The v1 release APK built by CI was 5.3 MB. The v2 number comes from CI.
