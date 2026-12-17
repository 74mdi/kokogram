kokogram for Windows
====================

Run kokogram-client.exe. Nothing is installed and nothing is written outside your own user folder:
the database and settings live under %APPDATA%\kokogram.

What this build is: the same desktop client as the Linux packages, compiled on Windows in CI. It has
never been run on Windows by the people who wrote it, and it is not signed, so Windows will warn you
the first time you start it (More info -> Run anyway).

It talks plain http to a server you choose; put HTTPS in front of it for real use. If you host your
own, the server is a single Bun process with a SQLite file, see the self-hosting page.

If something does not work, the interesting detail is usually what the window showed and what you had
just clicked. Please say which part of the app was open when it happened.
