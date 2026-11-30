<script lang="ts">
  import InstallCmd from "$lib/InstallCmd.svelte";
</script>

<svelte:head>
  <title>Kokogram, a private messenger</title>
  <meta name="description" content="Kokogram is a small private messenger. End-to-end encrypted chats, a username and a password, and a server you can host yourself." />
</svelte:head>

<section class="hero">
  <div class="hero-text">
    <h1>Chat that stays private.</h1>
    <p class="lede">Kokogram is a small messenger for people who want a conversation to stay between the people in it. Everything is end-to-end encrypted on your device. The server holds ciphertext and cannot read it.</p>
    <p>Your whole identity is a username and a password. No email, no phone number, no profile to fill in. The server is one script you can run on your own machine.</p>
    <div class="row">
      <a class="btn" href="/app/" data-sveltekit-reload>Open web app</a>
      <a class="btn quiet" href="/download">Download</a>
      <a class="btn quiet" href="/docs/self-hosting">Host it yourself</a>
    </div>
    <p class="fine">The server still sees who talks to whom and when. <a href="/docs/privacy">What that means</a>. The name is from "coucou", a friendly French hello.</p>
  </div>
  <figure>
    <img src="/screenshots/android-chat.webp" width="480" height="760" alt="The Android app showing a chat with two pictures and a few messages" />
    <figcaption class="fine">The Android app.</figcaption>
  </figure>
</section>

<section>
  <h2>What you get</h2>
  <ul class="list">
    <li><b>Username only</b><span>3 to 32 characters from a to z, 0 to 9, underscore, dot and hyphen, not case sensitive. Nothing else to fill in, and nothing else to leak.</span></li>
    <li><b>Encrypted end to end</b><span>Olm, the Double Ratchet, from the audited vodozemac library. One Rust crate does the cryptography for every client. Compare safety numbers to be sure of who you are talking to, and Kokogram warns you if a key changes.</span></li>
    <li><b>Chats, groups and notes</b><span>Direct messages, groups, and a note to yourself. Replies, edits, deletes, pins, mutes and an archive.</span></li>
    <li><b>Pictures and profile pictures</b><span>Send a picture or set your own. Pictures are drawn again before they leave your device, so the location and camera details inside the file are not sent.</span></li>
    <li><b>Works offline</b><span>Messages you write without a connection wait in an outbox and go out once, in order, when you are back. The server keeps undelivered mail for 30 days, then drops it.</span></li>
    <li><b>Notifications without Google</b><span>Android uses UnifiedPush and a foreground service, the web uses Web Push. There is no Firebase anywhere.</span></li>
    <li><b>Four clients, one design</b><span>Web, desktop, Android and iPhone. <a href="/docs/clients">What is tested and what is only built</a>.</span></li>
    <li><b>Small to host</b><span>A Bun server and one SQLite file. No Postgres, no Redis. It idles at about 32 MB of memory.</span></li>
  </ul>
</section>

<section class="host">
  <h2>Run your own server</h2>
  <p>One script. As root on Debian it installs a service that survives reboots. Anywhere else, run it without sudo and it keeps everything in one folder and runs in the foreground.</p>
  <InstallCmd />
  <p class="fine">Without sudo, drop <code>sudo</code> from the command. Needs Linux or macOS. <a href="/docs/self-hosting">Self-hosting guide</a>. <a href="/install.sh">Read the script first</a>.</p>
</section>
