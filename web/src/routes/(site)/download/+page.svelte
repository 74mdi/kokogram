<script lang="ts">
  import { onMount, tick } from 'svelte';
  import releases from '$lib/releases.json';
  import { repoUrl } from '$lib/links';
  import { latest, type Asset } from '$lib/releases';
  import { icons } from '$lib/icons';
  import InstallCmd from '$lib/InstallCmd.svelte';
  // The list built into the site is the starting point. The page then asks GitHub for the newest release, so a new tag shows up without a redeploy.
  let assets = $state(releases.assets as Asset[]);
  let tag = $state(releases.tag as string | null);
  let failed = $state(false);
  const repo = releases.repo ?? repoUrl.replace(/^https:\/\/github\.com\//, '');
  const labels: Record<string, string> = { deb: 'Debian, Ubuntu (.deb)', rpm: 'Fedora, openSUSE (.rpm)', appimage: 'Any Linux (AppImage)', flatpak: 'Flatpak (.flatpak)', apk: 'Android (APK)', ipa: 'iPhone (.ipa, unsigned)' };
  const order = Object.keys(labels);
  const sorted = $derived(assets.filter((a) => a.kind in labels).sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind) || a.name.localeCompare(b.name)));
  const size = (n: number) => (n < 1048576 ? Math.max(1, Math.round(n / 1024)) + ' KB' : (n / 1048576).toFixed(1) + ' MB');
  const label = (a: Asset) => labels[a.kind];
  onMount(async () => {
    if (!repo) return;
    try {
      const rel = await latest(repo);
      if (rel) {
        assets = rel.assets;
        tag = rel.tag;
      }
      failed = false;
    } catch {
      failed = assets.length === 0;
    }
    await tick();
    const s = document.createElement('script');
    s.src = '/detect-os.js';
    document.body.append(s);
  });
</script>

<svelte:head>
  <title>Download, Kokogram</title>
  <meta name="description" content="Download Kokogram for Linux, Android and iPhone, or run the server yourself." />
</svelte:head>

<div class="prose">
  <h1>Download</h1>
  {#if assets.length}
    <p class="fine">Release {tag}. <a href="https://github.com/{repo}/releases/download/{tag}/SHA256SUMS">SHA-256 sums</a>, <a href="https://github.com/{repo}/releases/tag/{tag}">all files</a>.</p>
    <ul class="dl">
      {#each sorted as a}
        <li data-kind={a.kind}>
          <a href={a.url} title={a.sha256 ? 'sha256 ' + a.sha256 : a.name}>
            <svg viewBox={icons[a.kind]?.viewBox} width="20" height="20" fill="currentColor" aria-hidden="true"><path d={icons[a.kind]?.d} /></svg>
            <span class="name">{label(a)}</span>
            <span class="meta">{size(a.size)}</span>
          </a>
        </li>
      {/each}
    </ul>
    <p class="fine" id="detected" hidden></p>
  {:else if failed}
    <p>Could not reach GitHub to list the latest release. The files are on the <a href="{repoUrl}/releases/latest">releases page</a>.</p>
  {:else}
    <p>No release has been published yet, so there is nothing to download.</p>
  {/if}
  <h2>Install</h2>
  <ul class="fine">
    <li>Debian, Ubuntu: <code>sudo apt install ./kokogram_*_amd64.deb</code></li>
    <li>Fedora, openSUSE: <code>sudo dnf install ./kokogram-*.x86_64.rpm</code> (openSUSE: <code>sudo zypper install ./kokogram-*.x86_64.rpm</code>)</li>
    <li>Any Linux: <code>chmod +x kokogram-*.AppImage &amp;&amp; ./kokogram-*.AppImage</code></li>
    <li>Flatpak: <code>flatpak install --user ./kokogram-*.flatpak</code>, then run <code>flatpak run chat.kokogram.kokogram</code></li>
    <li>Android: Android 8 or newer, arm64. The APK is signed with a debug key, so Android asks you to allow installs from your browser or file manager. It has not been run on a device.</li>
    <li>iPhone: needs iOS 12 or newer. The .ipa is not signed, so iOS will not install it as is. Use TrollStore, a jailbreak, or sign it yourself with a sideloader. Built in CI, never run on a device.</li>
    <li>Windows and macOS: no packages yet. The Windows build compiles and its platform tests pass on
      a Windows runner in CI, but it has never been run on Windows, and the macOS build has never been
      compiled at all. No installer exists for either. Build from source and tell us what breaks, or
      use the web app.</li>
  </ul>
  <p class="fine">The Linux client adds kokogram to the app menu. The tray icon needs a StatusNotifier host: KDE has one, GNOME needs the AppIndicator extension.</p>
  <h2 id="server">Run your own server</h2>
  <p>One script. As root on Debian it installs a service that survives reboots. Anywhere else, run it without sudo and it keeps everything in one folder and runs in the foreground.</p>
  <InstallCmd />
  <p class="fine">Without sudo, drop <code>sudo</code> from the command. Needs Linux or macOS. <a href="/docs/self-hosting">Self-hosting guide</a>. <a href="/install.sh">Read the script first</a>.</p>
  <h2>Build from source</h2>
  <p>You need Rust stable and a C compiler.</p>
  <pre><code>git clone {repoUrl || '<repository url>'}
cd kokogram
cargo build --release -p kokogram-client</code></pre>
  <p>The binary is <code>target/release/kokogram-client</code>. The server is a Bun app: see the <a href="/docs/self-hosting">self-hosting guide</a>.</p>
</div>
