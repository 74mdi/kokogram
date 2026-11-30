<script lang="ts">
  import InstallCmd from "$lib/InstallCmd.svelte";
</script>

<svelte:head>
  <title>Kokogram, a small chat app</title>
  <meta name="description" content="Kokogram is a lightweight Discord-style chat app. Servers, channels and direct messages. A username is your whole identity. You can host it yourself." />
</svelte:head>

<section class="hero">
  <h1>Chat that stays small.</h1>
  <p class="fine">Kokogram, from "coucou", a friendly French hello.</p>
  <p>Servers, channels, direct messages and invites. A username is your whole identity: no avatar, no bio, no nickname. One Rust server you can run on a cheap VPS.</p>
  <div class="row">
    <a class="btn" href="/app/" data-sveltekit-reload>Open web app</a>
    <a class="btn quiet" href="/download">Download</a>
    <a class="btn quiet" href="/docs/self-hosting">Host it yourself</a>
  </div>
  <p class="fine">Version 1 has no end-to-end encryption. The server can read messages. <a href="/docs/privacy">What that means</a>.</p>
</section>

<section class="host">
  <h2>Run your own server</h2>
  <p>One line on a Debian machine installs Bun, sets up a service that survives reboots, and prints your server link. It then updates itself every night and rolls back if the new version does not start; set KOKOGRAM_AUTOUPDATE=0 to turn that off.</p>
  <InstallCmd />
  <p class="fine">Debian only for now. It runs the Bun server; the Rust server is the canonical one. <a href="/docs/self-hosting">Self-hosting guide</a>. <a href="/install.sh">Read the script first</a>.</p>
</section>

<section>
  <h2>Screenshots</h2>
  <p class="fine">Real renders: the Linux desktop client, and the Android app on an emulator set to a Galaxy S24 Ultra screen (1440 x 3120, 505 dpi), system bars cropped.</p>
  <div class="shots">
    <img src="/screenshots/desktop-chat.webp" width="3840" height="2160" alt="The desktop client showing the general channel of a demo server" />
  </div>
  <div class="shots phones">
    <img src="/screenshots/android-chat.webp" width="1440" height="2890" alt="The Android app showing a channel" loading="lazy" />
    <img src="/screenshots/android-appearance.webp" width="1440" height="2890" alt="The Android appearance sheet" loading="lazy" />
  </div>
</section>

<section>
  <h2>What it is</h2>
  <ul class="list">
    <li><b>Username only</b><span>3 to 32 characters from a to z, 0 to 9, underscore, dot and hyphen. Not case sensitive. There is nothing else to fill in.</span></li>
    <li><b>Servers and DMs</b><span>Channels inside servers, invite codes, owner, admin and member roles, and direct messages.</span></li>
    <li><b>Works offline</b><span>Messages you send without a connection wait in an outbox and go out once, in order, when you are back. Reconnecting resumes where you left off.</span></li>
    <li><b>One design</b><span>The desktop app, the Android app and the web client share one set of tokens, one font and one set of icons. Dark, light, AMOLED and high contrast.</span></li>
    <li><b>Self-hosted</b><span>One static binary and one SQLite file. No Postgres, no Redis.</span></li>
  </ul>
</section>

<section>
  <h2>Measured</h2>
  <p>These numbers come from a 1 CPU sandbox on loopback, not from a phone or a production server. The method is in the repository (<code>scripts/bench.sh</code>).</p>
  <div class="scroll">
    <table>
      <thead><tr><th>What</th><th>Measured</th></tr></thead>
      <tbody>
        <tr><td>Server, idle memory</td><td>4.3 MB</td></tr>
        <tr><td>Server binary</td><td>2.3 MB, stripped release build</td></tr>
        <tr><td>Server, peak memory</td><td>23.9 MB, while hashing a password at sign-up (Argon2 uses a burst of memory)</td></tr>
        <tr><td>Message delivery, loopback, 120 messages</td><td>median 0.39 ms, 99th percentile 0.47 ms</td></tr>
        <tr><td>Desktop client, idle memory</td><td>23 to 24 MB</td></tr>
      </tbody>
    </table>
  </div>
</section>
