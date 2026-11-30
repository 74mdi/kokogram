<script lang="ts">
  import InstallCmd from "$lib/InstallCmd.svelte";
</script>

<svelte:head>
  <title>Kokogram, a private messenger</title>
  <meta name="description" content="Kokogram is a small private messenger. End-to-end encrypted chats, a username and a password, and a server you can host yourself." />
</svelte:head>

<section class="hero">
  <h1>Chat that stays private.</h1>
  <p class="fine">Kokogram, from "coucou", a friendly French hello.</p>
  <p>Direct messages and a note to yourself, end-to-end encrypted on every device. A username is your whole identity: no email, no phone number, no profile. The server only holds ciphertext, and you can run it yourself.</p>
  <div class="row">
    <a class="btn" href="/app/" data-sveltekit-reload>Open web app</a>
    <a class="btn quiet" href="/download">Download</a>
    <a class="btn quiet" href="/docs/self-hosting">Host it yourself</a>
  </div>
  <p class="fine">The server cannot read messages. It still sees who talks to whom and when. <a href="/docs/privacy">What that means</a>.</p>
</section>

<section class="host">
  <h2>Run your own server</h2>
  <p>One script. As root on Debian it installs a service that survives reboots. Anywhere else, run it without sudo and it keeps everything in one folder and runs in the foreground.</p>
  <InstallCmd />
  <p class="fine">Without sudo, drop <code>sudo</code> from the command. Needs Linux or macOS. <a href="/docs/self-hosting">Self-hosting guide</a>. <a href="/install.sh">Read the script first</a>.</p>
</section>

<section>
  <h2>Screenshot</h2>
  <p class="fine">The web client, a real render from a test run.</p>
  <div class="shots">
    <img src="/screenshots/web-chat.webp" width="1200" height="800" alt="The web client showing a chat with another user" />
  </div>
</section>

<section>
  <h2>What it is</h2>
  <ul class="list">
    <li><b>Username only</b><span>3 to 32 characters from a to z, 0 to 9, underscore, dot and hyphen. Not case sensitive. There is nothing else to fill in.</span></li>
    <li><b>End-to-end encrypted</b><span>Olm, the Double Ratchet, from the audited vodozemac library. One Rust crate serves every client. Compare safety numbers to be sure of who you talk to.</span></li>
    <li><b>Chats and notes</b><span>Direct messages and a note to yourself, with replies, edits, deletes, pins, mutes and an archive.</span></li>
    <li><b>Works offline</b><span>Messages you send without a connection wait in an outbox and go out once, in order, when you are back.</span></li>
    <li><b>Four clients</b><span>Web, desktop, Android and iPhone, on one design. <a href="/docs/clients">What is tested and what is only built</a>.</span></li>
    <li><b>Self-hosted</b><span>A Bun server and one SQLite file. No Postgres, no Redis.</span></li>
  </ul>
</section>
