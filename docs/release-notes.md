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
- Driven with a second account against a real server: with nothing open, a message raised a notification and was not marked
  read; with the window in the background and the chat open, a message raised a notification and was not marked read. The
  "chat open and focused, so nothing is raised and it is marked read" half was NOT driven: the click that should have opened
  the chat did not land, so it stays unproven by driving and is covered by the rule's test alone. docs/claims.md says so.
