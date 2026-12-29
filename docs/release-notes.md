Kokogram 0.12.9 puts the chat you just talked in at the top, and fixes three other things that were telling you something
untrue.

What is new:

- The chat list is ordered by activity: the note to yourself first, then pinned chats, then the chat that moved most
  recently. It was in the order the chats were created, so the conversation you had just used sat wherever it had been
  made - and the note to yourself was first only if it happened to be made first. The list now moves the moment a message
  is sent or arrives, and every client agrees on the order.
- A muted chat keeps its unread count, drawn quietly. Muting is about sound. Android, the desktop and iOS were hiding the
  count altogether, so a chat with messages waiting looked empty.
- "Someone is typing" no longer blinks off while they are still typing. Android cleared it after three seconds, which is
  exactly how often the other side sends the signal, so the line expired just before the next frame arrived. It stays for
  five seconds now, as it already did on the web, the desktop and iOS.
- Archived chats have a way back on the phones. The web and the desktop could show you what you had archived; Android and
  iOS hid archived chats with no way to see them at all, so the only control that restored one was inside the chat that
  had just disappeared from the list. Both now offer a quiet "Archived" row that opens.

What was and was not run, per client:

- Server: the whole suite is green (99 tests), including a new one that sends a message and checks the chat's activity
  survives both devices taking their copy of it - it fails if that write is removed. The column that holds it is the only
  durable place for the fact, because the messages themselves are deleted once a device has them.
- Android: 98 JVM tests green. The list order, the muted count and the typing window each have a test that fails with the
  old behaviour put back. The device-level emulator run is separate from this release and reports on its own schedule.
- Web: 70 tests green, including the new order rule and the receipts tests from 0.12.8 that run against a real server.
  The desktop compiles with the same comparator and has a test of its own (20 tests).
- iOS: unbuilt, and not described as anything else. The macOS runner that builds the iPhone app was never handed out, so
  not one step of that job ran and the Swift in this release has not been compiled anywhere - this is not a build that
  failed, it is a build that never started. The nightly iOS job at 04:00 UTC is the first thing that will compile it, and
  whatever it finds is fixed in 0.12.10. Nothing about iOS in this release has been run.
