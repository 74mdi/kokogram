Kokogram 0.12.16 tells a device that has just signed in that the account has another one, because a message sent to a
device that is gone is not copied anywhere else.

What is new:

- A new device says once, plainly, that the account has another device, and what that means: messages sent to the other
  device are not copied here, so if it is gone, some of them may never arrive. The server keeps a message for a device that
  has not taken it yet and drops what is left after a window (`KOKOGRAM_MAILBOX_DAYS`, thirty days by default), and nothing
  told the person on the new device that those messages had ever existed. The line is dismissible, it is remembered per
  account on that device so it is said once, and it is not shown when the server cannot be asked.
- The phone's chat list now shows what the app has to say. It had no notice line at all: a notice raised at sign-in, and
  any error from an action taken from the list, was drawn only inside a chat, so it was invisible until a chat was opened.
  The notice line is one composable shared by the chat and the list.

What was and was not run:

- The rule is one small function per client, and each has the same tests: `web/src/lib/devices.test.ts` (5), Android's
  `OtherDeviceNoticeTest` (3) and iOS's `OtherDeviceNoticeTests` (3). On Android the test was also made to fail on purpose -
  with the "once" condition removed, the test that asserts it fails - so the pass means something.
- The browser half was driven in a real browser against a real server, three browser contexts as three devices
  (`web/e2e/devices.mjs`, a CI check now): the account's first device is told nothing, the second is told in exactly the
  rule's words, dismissing it survives a reload, and a third device is told as well because it has never been told. Its
  picture is the sidebar of the second device with the line on it.
- The Android screen is a render, not a capture from a phone: Robolectric draws the real composable with the real words
  to a PNG (`OtherDeviceUiTest`). The frame shows the chat list's notice slot on the list's own background, with no chats
  in it, because the test draws the slot and not a signed-in account.
- iOS is compile-only and unrun, as every iOS change is: the nightly build proves the Swift compiles, and nothing proves
  the alert appears.
- The desktop does not have the line. It is a client of its own in Rust, not the web client in a window, and this release
  did not change it; a frame of the released AppImage signed in as a second device shows the chat list without it.
