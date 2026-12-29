Kokogram 0.12.18 answers a mistyped server address in words, and asks before signing out of the browser.

What is new:

- A server address that cannot be understood is now answered with something to act on: "the address needs http:// or
  https:// and a port, like http://127.0.0.1:8080". A half-typed port used to print the URL library's own error, which
  named a variant and pointed at no field, at the one moment a person is most likely to have mistyped something.
- Signing out of the browser asks first, and says what it costs: this browser forgets its keys and every message it holds,
  and they are not on the server, so they cannot be fetched back. It used to do that on one click, with nothing saying so.

What was and was not run:

- The words for a bad address are pinned by `rest::tests::a_mistyped_server_address_is_said_in_words`, which asserts the
  sentence and that the library's wording is gone, and the screen itself is `desktop-0.12.18-bad-address.png` below: this
  release's AppImage, downloaded and run, with `http://127.0.0.1:808x` typed into the address field. It is a picture, not a
  build artifact, so it is not in SHA256SUMS.
- The sign-out question is driven in a real browser against a real server (`web/e2e/keys.mjs`, the `claims` workflow, run
  52504245601): the first click only asks and the keys are still there, the confirmed click wipes them, and the next sign-in
  is a different identity rather than a restored one. The same run proves the sentence on the login screen, "your keys stay
  in this browser": the identity the browser holds appears in none of the request bodies, and the server's own tables hold
  public keys and a token hash only.
- `docs/claims.md` now lists every sentence the app says about itself, what would show it false, and whether that has been
  run. Five sentences are checked; three are named as unchecked, which is the honest state rather than a green tick.
