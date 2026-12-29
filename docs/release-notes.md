Kokogram 0.12.13 makes a muted chat stay quiet in the browser too, and stops a release page from waiting for a macOS
runner.

What is new:

- Muting a chat silences the browser. The web runs its own engine rather than the shared core, so 0.12.11's fix did not
  reach it: the browser was quiet only because the screen that draws the alert filtered muted chats itself - right by
  accident, and in the opposite place from where the rule lives. The web's engine raises no alert for a muted chat now,
  so that screen has nothing left to get wrong. A muted chat still keeps its unread count.
- A release page goes up as soon as the files exist. The publish job used to wait for the iPhone job, which waits for a
  macOS runner that GitHub hands out when it has one, so a release could sit unpublished for hours while the phone, the
  desktop and the browser files were ready. The iPhone build now attaches itself to the published release when a runner
  appears, with the checksum file beside it updated to include it and the sentence saying the build is missing taken back
  out of these notes.

What was and was not run, per client:

- Web: two suites, each proving both halves - nothing while muted, the alert back after unmuting, so silence cannot pass
  for a broken connection. `engine.e2e.test.ts` mutes a chat over the real server, sends a message, asserts the unread
  count moved and the notification count did not, then unmutes and asserts the alert returns. `web/e2e/notify.mjs` does
  the same through the real screen in a browser, printing "a muted chat raises nothing, even from behind" and "unmuting
  brings the alert back, so the silence was the mute", and ends "all notification checks passed". Both ran green in ci run
  52467109826; ci on 8ace452, the commit before this release, was green too.
- Core, Android and desktop: their code is unchanged in this release and their suites ran in the same CI. The core's
  `a_muted_chat_makes_no_sound` is still what proves a muted chat raises no notification on the phone and the desktop.
- The iPhone build attaching itself has never run: no macOS runner has been handed out since that step was written, so it
  is untested code. iOS is also still unbuilt - nothing added to the iPhone app since 0.12.7 has been compiled anywhere.
  This release does not change the iPhone app.

What happened to 0.12.12:

- Its tag run never started. This release workflow calls the iPhone workflow, that workflow's packaged-app job now asks to
  write the release it attaches its IPA to, and a called workflow cannot ask for more than the job that calls it allows.
  The calling job granted nothing and this repository's default token is read-only, so GitHub refused the whole run at
  startup ("workflow file issue") and published nothing. The grant is in the calling job now. The 0.12.12 tag stays where
  it is and this release carries the same changes.
