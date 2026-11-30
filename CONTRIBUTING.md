# Contributing

Small, focused pull requests are welcome.

- One logical change per commit, in conventional-commit form
  (`feat:`, `fix:`, `docs:`, `chore:`). Write the message like a person:
  plain, specific, no hype.
- Run the relevant tests, lint and type-check before you push. Never push
  a red build. If main breaks, fix forward in a new commit; no force-push.
- No placeholder content, dead buttons, fake data or unused dependencies.
  If something is not done, say so in the PR description.
- Prose (docs, UI strings, comments) stays short and human. No filler
  words, no em-dash habits.
- The crypto lives in one crate. Do not add a second implementation of any
  primitive, and do not invent crypto.
