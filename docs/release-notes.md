Kokogram 0.12.1 makes a group message reach everyone, and a mention arrive as a mention.

0.12.0's release run stopped at the Linux AppImage step: the packaging tool downloads its runtime once and that
fetch was refused, so nothing was published for 0.12.0. 0.12.1 is the same code with the packaging fixed - the
runtime is fetched with retries and handed to the tool - and it is the release to install.

What is new:

- A group message is sent in as many frames as the server allows. A message is one encrypted copy per member device,
  and one frame may carry only twenty of them, so a group with more devices than that used to be refused whole:
  nothing was sent and nothing said why. The server now tells every client how many a frame may carry, the client
  splits the message to fit, and the message counts as sent only when every part is acknowledged. Proved on the
  desktop with a group of 24 target devices: two frames of 20 and 4, both acknowledged, one message in the thread.
- If the connection drops between the parts of a message, the message stays marked as sending and goes out again
  when the connection is back. A part the server already stored is not stored twice: the retry is acknowledged from
  the copy that is there, so a device never receives the same part twice. Nothing is shown as sent until every part
  has been.
- The desktop can mention someone in a group: type `@`, the members who match are listed, and Tab or Enter completes
  the name. The person mentioned sees it highlighted in their own client, in their own accent colour.
- A send that fails now says why and puts your words back in the composer instead of clearing the field. A message
  waiting for the server says "sending" beside it, so it cannot pass for one that went.
- Typing notifications no longer send a frame per keystroke. A busy typist could spend the connection's whole frame
  budget, and the message that followed was refused because of it.
- The iPhone app's picture button and profile picture screen are built, and its tests run in CI: the run behind this
  release executed ten tests with none failing. A test job that executes no tests fails rather than passing.

What was and was not run, per client:

- Web: the recovery flow and search are driven in a real browser against the real server on every change.
- Desktop: the group send, the mention picker, the failed-send path and the received mention were driven against a
  real server, with screenshots, on two accounts with one client each. Two accounts on one machine need two
  displays or a second `XDG_CONFIG_HOME`, because two clients started the same way share one cache.
- Android: compile. `docs/android-test.md` lists the five things to try on a phone, in the order that would break
  first.
- iOS: built and tested on a simulator in CI, ten tests, none failing. Not run on a phone.

One thing worth knowing when you sign in somewhere new: a device only sees what was sent after it existed. Every
device has its own keys and a message is sealed to the devices that were there when it was sent, so a second device
starts with empty conversations. That is the encryption working, not a failed sync.

Upgrade note: signed with the same production Android key as 0.11.0, so it updates in place.

The release workflow publishes Linux .deb, .rpm, AppImage and Flatpak packages, an arm64 Android APK, an unsigned
iOS app, and a SHA256SUMS over exactly those files.
