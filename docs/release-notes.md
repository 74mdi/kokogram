Kokogram 0.12.17 brings the new-device line to the desktop, which is a client of its own and was left out of 0.12.16.

What is new:

- The desktop says once, above the chats, that the account has another device and what that means: messages sent to the
  other device are not copied here, so if it is gone, some of them may never arrive. The mark that it has been said is kept
  per account on this machine, beside the other flags, so it is said once and not on every launch, and it is not said at
  all when the server cannot be asked.

What was and was not run:

- The rule is `kokogram-ui/src/devices.rs` with three tests, the same cases the web, Android and iOS clients use, and the
  client builds with it.
- The screen is photographed from the released binary by the desktop-shots workflow, the same way the presence dot is: the
  account's first device is a browser, the desktop signs in as the same account from the downloaded AppImage, and the frame
  is that second device's chat list. `desktop-0.12.17-device-notice.png` below is that frame, taken from this release's
  AppImage; it is a picture, not a build artifact, so it is not in SHA256SUMS.
- 0.12.16 said the desktop carried the web client and so had the line. That was wrong, the frame of that release showed it,
  and this release is the fix.
