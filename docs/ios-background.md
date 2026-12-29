# iOS 12 background delivery

Status: built and compiled in CI up to 0.12.7, never run. Nothing added to the iOS app since 0.12.7 has been compiled -
see the note at the top of `docs/features.md`. No device or simulator was available, so
every claim about runtime behavior below comes from Apple's documentation for iOS 12, not
from a run.

## The problem

Kokogram has no Apple push key and no Google service, so the server cannot wake a
suspended iOS app. The server is a blind mailbox: it holds messages for 30 days, so
nothing is lost while the app sleeps. The only question is how late the alert is.

## What the app does

- `project.yml` sets `UIBackgroundModes: [voip]`. On iOS 12 this is the one mode that
  lets an app that is not playing audio or tracking location run in the background on a
  timer. App Store review rejects it for apps that are not VoIP, which does not apply to
  an unsigned IPA installed on a jailbroken phone.
- On entering the background the app calls `setKeepAliveTimeout(600)`. iOS then runs the
  handler about every 10 minutes (600 seconds is the lowest value it accepts). The
  handler calls `networkChanged()` in the core, which reconnects, fetches what the server
  holds and raises the local alerts, then schedules the next run.
- A background task covers the first few seconds after leaving the app.
- Coming back to the foreground reconnects at once.

Expected latency in the background is up to about 10 minutes. The app does not keep a live
socket, so there is no way for it to be faster than that without a push.

## Not done

- `setKeepAliveTimeout` is deprecated from iOS 13. The app targets iOS 12 only.
- Whether iOS 12 honors the timer for an app installed outside the App Store (it should:
  the mode is read from the Info.plist) is untested.
- A faster option on a jailbroken phone is a launch daemon that keeps the core connected
  without the app. That needs a separate root-installed package, which is not built here.
