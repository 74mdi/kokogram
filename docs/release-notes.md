Kokogram 0.12.15 stops the desktop from calling everyone offline when it is the desktop that has no connection, and fixes
two numbers in the browser.

What is new:

- The desktop says what it knows. A grey dot beside every chat and a header chip reading "offline" were both drawn from a
  presence set that the core empties whenever the socket closes, so losing the connection made every person in the list
  look gone. It follows the phone's rule now: with no connection the dot is a warning that this machine is offline, a dot is
  drawn only for someone the core says is here, and where nothing is known nothing is drawn at all.
- The browser's title counts an archived chat's unread. The number was the sum of the visible chats and the archive was
  never read, so messages waiting in an archived chat left the title with no number - which reads as nothing waiting. The
  archive rows carry their own counts now, so a number the title includes is not hidden in the list.
- The browser applies only the newest unread refresh. Two can be in flight when a message arrives mid-refresh, and the one
  that finished last used to win even when it had read older counts.

What was and was not run:

- The presence rule is the phone's (`Chat.kt`, `presenceDot`), copied rather than reinvented, and both clients now have the
  same function with a test: the web's `presence.test.ts`, the desktop's
  `a_dropped_socket_says_you_are_offline_rather_than_calling_everyone_offline`. On the web the three states were also
  driven in a real browser and photographed - a green dot, a warning dot after the server was stopped, and no dot once the
  other person closed their window - and that run is a CI check now. The desktop's drawing was not looked at: it compiles
  and its test passes, and nobody has seen it on a screen.
- The archived count is proved by unit test that an archived chat is counted and that a chat in both lists counts once. No
  browser run drives a chat into the archive yet, so that half is read and type-checked only.
- The ordering guard is proved by driving two refreshes in reverse: the older read starts first and finishes last, and the
  test asserts the newer map is the one applied. With the guard removed that test fails with the stale value applied last.
- iOS remains unbuilt: no macOS runner has been handed out, and nothing added to the iPhone app since 0.12.7 has been
  compiled anywhere. This release does not change the iPhone app.
