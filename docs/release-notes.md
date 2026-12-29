Kokogram 0.12.10 fixes an app that could never update itself, and stops the update bar covering your conversations.

What is new:

- Updating from inside the app can find the file it needs now. It looked for a file called `app-release.apk`, and every
  release ships `kokogram-<version>-android-arm64.apk`, so the check failed every single time and the app could never
  install a new version by itself. It reads the release's own file list now, and the checksum it verifies against is that
  release's published one. That was checked against this release's own file list and the file itself; nobody has yet
  installed an update from inside the app on a device, so the last step is untried.
- The update bar is in Settings, beside the switch that turns update checks on, instead of across the top of the chat list
  where it could cover the conversation you were reading.
- A failed update says something you can act on. It used to say "no checksum for the apk", which is a sentence about a
  file; now it says what happened to the update, and only offers "retry" when trying again can change the answer.
- The safety numbers sheet no longer says "no devices known yet" under a header that says "online". Presence and the keys
  to compare are different facts, and the line now says which one is missing and when it arrives.
- iOS: the connection line follows the socket rather than keeping its first reading, the app returns to the sign-in screen
  when the session ends instead of showing a chat list with nothing behind it, and a changed safety number or a message
  that could not be decrypted is announced from the chat list rather than only inside the one chat that was open.

What was and was not run, per client:

- Android: 100 JVM tests green. `UpdaterTest` reads the app's name and hash out of a release-shaped SHA256SUMS and asserts
  that the name the app used to look for appears in none of it, which is the defect written as a test; it also checks which
  failures offer retry. `SheetBodyTest` covers the safety-numbers line. The device-level emulator run builds the same
  code and reports on its own schedule.
- Server, web and desktop: unchanged in this release.
- iOS: unbuilt. These are the changes that were compile-only in 0.12.9, and they are still compile-only: the macOS runner
  that builds the iPhone app was never handed out, so no step of that job ran and nothing about iOS here has been
  compiled, run or proven. There is no fix to follow, because nothing failed - a build that never started is not a build
  that broke. The first job that actually compiles it is the evidence, and it is either a release whose runner arrives or
  the nightly.

The iOS build is not attached to this release: the macOS runner that builds it was never handed out. It is attached to this tag when one is.


