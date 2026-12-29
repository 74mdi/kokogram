Kokogram 0.12.8 stops telling people you read a message you never saw.

What is new:

- A message that arrives while the app is off screen is no longer marked read. The read receipt says "I have seen this" to
  the person who wrote it, and the app was sending it for messages that arrived with that chat open in the background -
  a phone in a pocket reported its messages as read. The core knows now whether the app is on screen, and marks nothing
  read while it is away; Android reports it when it comes on screen and when it leaves.
- The web and iOS clients keep the previous behaviour until their own lifecycles are wired to the same signal. That is
  stated here rather than left to be discovered.

What was and was not run, per client:

- Android: `read_receipt_visibility` proves it against a real server, and fails without the guard - the first message is
  read and the receipt arrives, the app is pocketed, a second message arrives and the model's own path marks the chat
  read, and the other person is not told. The core's whole suite is green (59 unit tests and every integration test).
- iOS: unproven, and unchanged by this release. The nightly iOS run is the first evidence those tests have ever produced.
- Web and desktop: unchanged in this release.

