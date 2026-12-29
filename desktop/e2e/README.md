# Driving the desktop client

Scripts here run a released desktop binary against a real server and check what a person would actually meet, rather than
what the code says it does. They are not part of ci: they need a display, a browser-free second account and minutes, and a
failure in one is a finding to be fixed, not a red build on someone else's commit.

## `notifications.sh`

Checks the sentence in Settings: "Notifications show the sender and the message by default, and only for chats you are not
looking at." One message in each of three states, and both halves of the answer - whether a notification was raised, and
whether the message was marked read, which is the receipt the sender gets.

```
BIN=/tmp/appimg19/AppRun LABEL=v0.12.19 ./notifications.sh
```

Needs `Xvfb`, `xdotool`, `scrot`, `python3` with PIL, `bun` and `cargo`.

How it works, because each piece is a decision worth keeping:

- **The second account is `second-account/`**, a core with no window. It signs in as the peer, opens the chat, sends one
  message, and prints whether the desktop marked it read. A notification that did not appear is visible in a picture; a
  read receipt that should never have been sent is not, and this is the only way to see it.
- **The notifier is a script on `PATH`** that records its arguments to `/tmp/notify.log`. A machine running this has no
  notification daemon, and the question is what the app asked for, not what a daemon drew.
- **The geometry comes from the frame, not from a constant.** The app sets its own window size (1100x720 on this screen), so
  coordinates read off a differently-sized capture miss. `ROW_Y` is the second row of the chat list on a 900x700 screen;
  `NOTICE_X`/`NOTICE_Y` are the new-device notice's close button.
- **The click that opens the chat is asserted**: the header crop must change, or the script stops. A run whose click missed
  looks exactly like a passing run otherwise, and that is how a false "it works" gets written down.
- **A before-and-after across two releases is the strongest form of this.** Run it with `BIN` pointing at the old AppImage
  and then the new one; a state that changes between them is the fix, and a state that does not is a regression the run just
  caught.
