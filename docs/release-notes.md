Kokogram 0.12.19 stops the desktop from treating the chat you opened once as the chat you are always looking at.

What is new:

- The desktop tells the core which chat is on screen, because that decides two things: a message arriving in the chat you
  are looking at is marked read on your behalf, and every other chat raises a notification. It told the core when a chat was
  opened and never again, so the first chat opened stayed "being looked at" for the life of the process: messages arriving
  in it were marked read while the window sat in the background, a receipt went to the sender, and no notification was
  raised. The foreground now follows the window's focus, and signing out clears it so the next account does not inherit it.

What was and was not run:

- The rule is `foreground_for` with `a_window_in_the_background_is_not_looking_at_a_chat`, which fails when the focus is
  ignored. The other two clients already did this - Android sets and clears it in `onStart`/`onStop`, the web has
  `setVisible` with a test - so this is a desktop bug, not a gap in the design.
- Driven with two accounts on the released binaries, one message in each of three states. The second account is a core with
  no window that sends and then reports whether the desktop marked its message read; the notifier is a script that records
  what it was asked to show, because a runner has no notification daemon. Same harness, same clicks, both releases:

  | state | 0.12.18 | 0.12.19 |
  | --- | --- | --- |
  | nothing open, window focused | notified, not marked read | notified, not marked read |
  | chat open, window focused | no notification, marked read | no notification, marked read |
  | chat open, window in the background | **no notification, marked read** | notified, not marked read |

  The third row is the bug and the fix. The click that opens the chat is asserted on the pixels - the header has to stop
  saying the note-to-self name - so a click that missed fails loudly instead of producing a run that looks fine.
  `desktop-0.12.19-background.png` is the fixed case; the second window in the frame is the second instance that took the
  focus, which is how the background state was made.
