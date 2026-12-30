Kokogram 0.12.36 says when it could not ask which devices are linked.

What is new:

- Settings -> Linked devices showed nothing at all when the server could not be reached. The card asked the server for the
  list, got a failure, and drew the failure as an empty list - so a signed-in account with two devices on it looked like an
  account with none, and the one card that could have told someone a device they did not recognise was there said the
  opposite. It now keeps the list that last arrived and says why the new ask did not: "could not ask the server which
  devices are linked: the server could not be reached", with "try again" under it. A first ask still in flight says
  "asking the server which devices are linked" instead of nothing. Neither state can be read as "no devices are linked".
- The Blocked card directly above it was already doing this. This was the card that had been left out.

What was and was not run:

- The desktop drive ran against the published AppImage from this release, sha256
  dd6c39b9617d80acb2277e50d8a9cbdf94a9e8e53e2d2d0ea77d70f1ed06f266, verified against the release's SHA256SUMS, with the
  marker typed into that run's window. Online the card lists both devices and "revoke all other devices"; with the server
  stopped and /healthz confirmed down, the same card keeps that list and adds the sentence and "try again".
- "try again" is wired to a fresh ask and is not clicked in that frame, so what it does with the server back has not been
  driven on this build.
- kokogram-ui: 44 tests, all passing. The new guard was watched failing (the line returning the list on a failed ask) before
  it was watched passing.
- The core was not changed: this is the desktop client's rendering of a failed ask. Android, iOS and the web client were not
  touched by this change and were not re-driven.

Kokogram 0.12.27 tells you when a block did not happen.

What is new:

- Pressing block when the server cannot be reached used to change nothing at all: no banner, no sentence, no sign that the
  block had not happened, while the person you meant to block could still write to you. The chat now says "alice is not
  blocked: the server could not be reached" right where you pressed it, with "try again" beside it, and pressing that once
  the server is back carries the block through - "You blocked alice. Their messages are refused."
- The same sentence appears in Settings above your blocked list, where the row that did not appear would have been.
- An unblock that fails says "alice is still blocked", with the same way back.
- The reason is said in words rather than transport detail: "the server could not be reached", "the client was busy",
  "something went wrong on this device", or the server's own words when it refused for a reason of its own. The URL and
  the connection error go to the log instead.

What was and was not run:

- The desktop drive, before and after, with the server killed at the moment of the block: on 0.12.26 the chat looked
  exactly as it had before the press; on this build the sentence appeared, and pressing "try again" with the server back
  left the blocked banner and closed the composer.
- The Settings surface shows the same sentence from the same state and has not been driven separately.
- iOS is untouched.

Kokogram 0.12.26 keeps a group card when the group cannot be made, names the member it refused, keeps what you typed
when it refuses, and says a failed removal in words a person can read.

This carries the group-card work tagged as 0.12.24 and 0.12.25, neither of which was released: 0.12.24 was cancelled
before it published because of a broken removal sentence, and 0.12.25 failed its build because its lock file still named
the previous version.

What is new:

- Making a group that the server refuses - a member who blocked you, for instance - leaves the new-group card on screen
  with the group name and the members still in it.
- The sentence names the member and says what was happening: "alice cannot be added to this group: one of you has blocked
  the other".
- Adding a member in the members card keeps the name in the field when it is refused, and clears it when it works.
- A removal that fails says what that means: "alice is not in this group", or "that person is not in this group" when no
  name was typed.
- While the new-group or members card holds a refusal, a click beside it and Esc leave it alone. Its own close control
  still closes it.

Kokogram 0.12.25 keeps a group card when the group cannot be made, names the member it refused, and says a failed
removal in words a person can read.

This carries the group-card work that was tagged 0.12.24; that release was cancelled before it published because its
removal sentence read "alice was not removed: not found". 0.12.25 replaces it: "alice is not in this group", or "that
person is not in this group" when no name was typed.

Kokogram 0.12.24 keeps a group card when the group cannot be made, and says which member and what happened.

What is new:

- Making a group that the server refuses - a member who blocked you, for instance - now leaves the new-group card on
  screen with the group name and the members still in it. Before, the card closed and the refusal came back into the
  new-chat card, so what you saw was a username field holding your group's name and a sentence about messaging somebody,
  with the members gone.
- The sentence is about the thing you were doing: "alice cannot be added to this group: one of you has blocked the other".
  Adding someone to a group is not messaging them, and the old wording said it was.
- Adding or removing a member no longer reports through a toast that expires. The reason sits under the field in the
  members card, and a removal that fails says so by name.
- While the new-group or members card holds a refusal, a click beside it and Esc leave it alone. Its own close control
  still closes it.

Kokogram 0.12.23 keeps the card when a chat cannot be made, instead of letting the next message go somewhere else.

What is new:

- Asking for a chat that the server refuses - a person who blocked you, for instance - now leaves the card on screen with
  the name still in the field and the reason under it: "you cannot message this person". Before, the card closed, a toast
  said the same words for four seconds, and the composer was left in the chat you were already in. If that was your notes
  to self - where the app opens after you sign in - your next message was accepted there and drawn as delivered while you
  believed you were writing to somebody else. Nothing about the send was wrong; the chat was.
- The card is modal, so while it is up the composer behind it cannot be typed into. Lift the block and press the card's
  check again and the chat opens with the name you already typed, with nothing to retype.
- While it holds a refusal, a click beside the card and Esc leave it alone. Its own close control still closes it. A
  stray click used to be able to take the sentence away and leave you back in an ordinary chat with no explanation.

Where the refusal lives, and where it does not: there is no chat to show it in, so the card is the only place it can live.
Dismissing the card is the end of that attempt, and nothing about it remains on screen afterwards. A toast that expired
told you nothing at all; the card tells you at the moment you can act on it.

What was and was not run:

- CI on 885431e: green (server, core end-to-end, web, Android, secrets scan).
- The desktop card itself has no automated test. It was driven end to end twice on a build of this commit under Xvfb:
  the blocked attempt leaving the card open with the refusal in it, and the same card retried after the block was lifted
  through the server API, opening the chat and delivering the message to a second signed-in client, which drew it and
  raised a notification. Both runs are recorded as frames, not as assertions.

Kokogram 0.12.22 tells a signed-out device why it was signed out, and draws the block it used to only enforce.

What is new:

- A device that was signed out is told the cause: "this device was signed out because the account was recovered on another
  device", or that it was signed out from another device, or that it signed out here. It used to say "invalid or revoked
  token", which is true and tells a person nothing they can act on. A token this server never issued still gets the old
  words, so nothing is invented for a session it cannot explain.
- A blocked conversation says so, for as long as it is true, with an unblock beside it. Before, the only sign was the
  "block" button disappearing, and the blocked list was only read when Settings opened, so a restart produced a chat that
  looked ordinary. There is also no field to type into while the block holds.
- Signing out asks first, with words on both buttons rather than two glyphs, and says what it costs this device.
- The window never opens wider than the screen it opens on. A window manager usually fits it; without one, the right-hand
  controls used to sit off the edge.

What was and was not run:

- Server suite: 103 tests, 0 fail. Core end-to-end: 10 passed. Desktop: 26 passed.
- Revocation: every path that reads devices was watched failing with its filter removed - authentication, device lookup,
  the device list, the mailbox, both bundle queries and envelope targeting - in `a revoked session is refused on every path
  that reads devices`.
- Driven on a desktop build of this tree: the recovered device's login screen with the cause; the sign-out dialog and the
  sign-out behind it; a blocked conversation after a restart; the autostart switch in four states.
- Not driven on the released binaries at the time these notes were written: the frames sent with the release are the ones
  to check.
- The window sizing is Linux/X11 only. Under Wayland the compositor sizes the window; Windows and macOS are unchanged and
  untested.
- Android, iOS and the web still show the generic "invalid or revoked token" for a revoked session. They keep it until
  their sign-in screens are next touched, and `docs/claims.md` says which client says which sentence.

Kokogram 0.12.21 draws the desktop's refusal, and puts it where it can be read.

What is new:

- The desktop now shows "you cannot message this person" when a send is refused. The sentence was already there in 0.12.20;
  what was missing was that it reached a screen. The connection event cleared the notice field, and the client re-announced
  that event on nearly every view, so the notice was set and wiped before a frame could draw it.
- That re-announcement was itself the defect. The event stream was keyed by the address of a value built beside the core, so
  it was torn down and rebuilt on almost every view; the core's own log shows one connect and no replayed welcome while the
  window counted 1012 "connected" events in 35 seconds. The stream is now built once.
- The toast sits above the composer rather than over the message field, so the first thing a person sees is not their own
  input box being covered.

What was and was not run:

- `cargo test -p kokogram-ui`: 25 passed.
- Driven end to end on a debug build of this tree against a real server: with the block in place, the frame taken after the
  send differs from the frame taken before it, and stays the same across three captures taken seconds apart. Before the fix
  those frames were byte-identical.
- Not yet driven on the released AppImage: the frame published with this release is the one to check, and it will be sent
  with the drive that produced it.
- The notice's own lifetime - that it leaves after its time is up - has not been watched expiring. The path is there and
  untested; `docs/claims.md` says so on that row.

Kokogram 0.12.20 tells a blocked sender something they can act on, and the claims list grows.

What is new:

- A blocked person's message is refused with "you cannot message this person" instead of the word "forbidden". The refusal
  itself is unchanged and is the server's; what changed is that the person reading it learns something. The server does not
  say who blocked whom, because it cannot honestly tell whether you blocked them or they blocked you, so the message does not
  claim to know.
- `docs/claims.md` gained the sentences nobody had written down: what the server actually stores for the look, the desktop's
  "start with the computer" switch (not checked), and the phone's connection words (covered on the JVM, never driven on a
  phone). Every row now says whether something ran and what it was.

What was and was not run:

- `a refusal says something` in the server's unit tests: a block becomes a 403 with those words, another forbidden case keeps
  its own words, and a forbidden with no message still says "forbidden".
- Driven end to end: with a block in place, the second account's client now reports
  `Server("you cannot message this person")` where it used to report `Server("forbidden")`, and the same send goes through
  after an unblock.
- The recovery half of "it restores access, not lost message history" is asserted in the end-to-end test but has never been
  watched failing; `docs/claims.md` says so on that row rather than leaving it implied.
