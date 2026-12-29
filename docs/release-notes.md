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
