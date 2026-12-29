# Sentences the app says about itself

Every one of these is a promise to a person, and a promise nothing checks is how a label comes to be wrong. Each row says
where the words are, what would show them false, and whether that thing has been run. "Not checked" is a real answer here,
not a to-do list: it means nobody has driven it, so treat the sentence as unproven.

| The words | Where | What would show it false | Checked |
| --- | --- | --- | --- |
| "Another device is signed in to this account. Messages sent to that device are not copied here…" | every client, once per device | the line missing on a second device, or shown twice, or shown when the account has one device | yes — `devices.test.ts`, `OtherDeviceNoticeTest`, `OtherDeviceTests` (iOS), `devices.rs`; `web/e2e/devices.mjs` in ci; `DeviceNoticeDeviceTest` on the emulator; `desktop-shots` frame from the released AppImage |
| "Saved on your account so your other devices follow. Only these three choices are stored, never messages." | web Settings, desktop Settings | the look not following to another device on its next start | yes — driven on the released desktop binary: appearance set through the API, app restarted, it opened light and pill |
| "Messages are end-to-end encrypted. Your keys stay in this browser." | web login | the identity the browser holds appearing in anything it sends, or the server's database holding it | yes — `web/e2e/keys.mjs` in the `claims` workflow (run 52503326717): the 8.9 kB identity appears in none of the request bodies, and the server's own tables hold only `identity_key`, `signing_key`, `spk_key`, `spk_sig` and a token hash. Signing out is a new device, not a recovered one |
| "Sign out of X? This browser forgets its keys and every message it holds." | web sidebar, before signing out | signing out on one click, or the words promising a loss that does not happen | yes — same script: the first click only asks and the keys are still there; the second wipes them, and the next sign-in is a different identity |
| "You blocked X. Their messages are refused." | web chat, and the phone | a blocked person's message arriving, or a silent drop instead of a refusal | yes — driven against a real server with two accounts: with the block in place the sender's client gets `Server("forbidden")` when it opens the chat, and after an unblock the same send goes through. The refusal is the server's, not the client's, and the sender is told rather than dropped |
| "Notifications show the sender and the message by default, and only for chats you are not looking at." | desktop Settings | a notification for the chat that is open, or one with no sender | partly — the sender-and-text half is `hidden_notifications_show_nothing_private`; the "not looking at" half was **false** until 0.12.19: the desktop told the core which chat was open and never told it when the window lost focus, so a chat opened once stayed "being looked at" for the life of the process. Fixed, and driven on the released binaries: 0.12.18 raised nothing and marked the message read with the window in the background; 0.12.19 raised a notification and left it unread, while still marking read the chat that was open and focused. Rule tested by `a_window_in_the_background_is_not_looking_at_a_chat` |
| "Recovery signs other devices out. It restores access, not lost message history." | web and iOS login | an old message readable on a device that was signed out by a recovery | yes — `a_recovery_phrase_gets_back_into_an_account_and_signs_the_old_device_out`: both old devices lose their session, and the recovered device has none of the messages the old one held (a note written before the recovery is asserted absent afterwards) |
| "Only the newest unread refresh may be applied" (behaviour, not words) | web | an older refresh finishing last and winning | yes — a test drives two refreshes in reverse and fails without the guard |

Two rules for this file:

- A row moves to "yes" only when something ran and its result is named here. A test that would pass either way does not
  count, and neither does reading the code.
- When a sentence turns out to be false, the sentence changes unless the code is what is wrong. The fix goes in the same
  commit as the row, so the file cannot drift away from the app.
