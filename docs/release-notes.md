Kokogram 0.12.7 stops the chat header claiming something it does not know.

What is new:

- The dot beside a chat's title was this phone's own connection, drawn next to the other person's name - so a direct
  message with someone whose app was closed read "online". It now shows that person's presence, which the core knows; when
  this phone has no connection the dot says "you are offline, messages send when you are back", in words that name whose
  state it is; and when nothing is known, nothing is drawn.

What was and was not run, per client:

- Android: `PresenceDotTest` holds the four cases - connected here with the peer not there (no dot, which was the bug),
  peer there (online), this phone offline (its own state), and a group (never a dot). It is a JVM test of the decision
  the header makes, not a device run.
- The encryption claim was checked rather than changed: the server's own database is asserted to contain no plaintext of
  any message, for direct messages and for groups, in the end-to-end tests. The shield in the header opens the safety
  numbers, and it is telling the truth.
- iOS: unproven, as in 0.12.6. The iOS tests run nightly now; the first result is theirs, not this release's.
- Web and desktop: unchanged in this release.

