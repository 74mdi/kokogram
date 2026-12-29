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
