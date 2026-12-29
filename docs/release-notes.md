Kokogram 0.12.14 keeps a message that arrives from someone whose encryption key changed, instead of throwing it away in
the browser.

What is new:

- A message from a changed key is held, not destroyed. When someone reinstalls or sets up a new device, their encryption
  key changes and the message they send next cannot be trusted until you have compared the new safety number. The phone,
  the desktop and the iPhone app have always held that message until you accept the new number. The browser did not: it
  acknowledged the message, marked it processed and showed nothing, so the server deleted its only copy - and the
  safety-number sheet said only that nothing new had been sent, which left you with no way to know something had been
  thrown away. The browser holds it now, unacknowledged, so a reload before you decide gets it again from the server, and
  accepting the new number opens it at once. The sheet says what happened and what accepting will do.

Nothing in the app itself changed:

- The desktop and Android files in this release come from the same source as 0.12.13, so there is nothing new to install
  in them. The fix is in the web client, and browsers get it from the site build of main - reloading the page is enough.

What was and was not run:

- The web's engine test builds the state a reinstall leaves behind - the sender with no session left, the receiver holding
  a pin that is not the key in use - sends a message, asserts it is not shown and that the key change is announced, then
  accepts the new number and asserts the message opens. Both halves matter: without the second one, "nothing appeared"
  would pass for a client that had simply dropped it again. It ran green in ci run 52475589245, beside the browser suite
  that drives a real background tab.
- The phone and the desktop are unchanged and their suites ran in the same CI. iOS remains unbuilt: no macOS runner has
  been handed out, and nothing added to the iPhone app since 0.12.7 has been compiled anywhere.
