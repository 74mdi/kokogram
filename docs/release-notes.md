Kokogram 0.12.5 keeps a message the server refuses, and says so instead of losing it.

What is new:

- A refused message no longer disappears. The phone writes a message before the server has it, so when the server refused
  one, the row used to be deleted while the composer had already cleared: the words were gone and a banner that goes away
  was the only sign anything had happened. The chat now shows "sending" while a message is on its way, and "not sent -
  tap to try again" when the server refused it, with the words still on the screen. A tap tries again, and a message is
  never retried on its own, because a refusal that will not change is not something a retry fixes.
- This release also carries the change 0.12.4 was cut for. 0.12.4's tag did not publish: its release run could not get a
  macOS runner for the iOS build, and the publish step waited on it. The tag stays where it is.

What was and was not run, per client:

- Android: the refused-message path is proved twice - against a real server (`a_refused_message_is_kept_and_says_it_failed`:
  blocked, sent, refused, kept, marked, unblocked, retried, delivered; and a retry that is refused again keeps the words
  and the flag), and on the JVM for what the screen draws (`PendingMessageTest`, four tests: "sending", "not sent", the
  words still there, and only the refused row is a control). No device run was spent on it, because the claim is about
  what the screen draws from the model's own state.
- iOS: not proven for this release. The iOS tests had never run at all - the workflow was wired to pull requests and to a
  release, and this project pushes straight to main - so they now run nightly, and the first real result comes with that
  run rather than with this release. The iOS build is attached to this release when a macOS runner is available.
- Web and desktop: unchanged in this release.

