<script lang="ts">
  import { onMount, tick } from 'svelte';
  import releases from '$lib/releases.json';
  import { repoUrl } from '$lib/links';
  import { latest, type Asset } from '$lib/releases';
  import { icons } from '$lib/icons';
  // The list built into the site is the starting point. The page then asks GitHub for the newest release, so a new tag shows up without a redeploy.
  let assets = $state(releases.assets as Asset[]);
  let tag = $state(releases.tag as string | null);
  let failed = $state(false);
  const repo = releases.repo ?? repoUrl.replace(/^https:\/\/github\.com\//, '');
  const labels: Record<string, string> = { exe: 'Windows installer', exe7: 'Windows 7, 8.1 installer', deb: 'Debian, Ubuntu (.deb)', rpm: 'Fedora (.rpm)', appimage: 'AppImage', flatpak: 'Flatpak', arch: 'Arch (PKGBUILD)', apk: 'Android (APK)', ipa: 'iPhone (.ipa, unsigned)' };
  const order = Object.keys(labels);
  const sorted = $derived([...assets].sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind) || a.name.localeCompare(b.name)));
  const size = (n: number) => (n < 1048576 ? Math.max(1, Math.round(n / 1024)) + ' KB' : (n / 1048576).toFixed(1) + ' MB');
  const label = (a: Asset) => (a.kind === 'arch' ? (a.name.endsWith('-bin') ? 'Arch (PKGBUILD, prebuilt)' : 'Arch (PKGBUILD, from source)') : labels[a.kind]);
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
  <meta name="description" content="Download Kokogram for Linux, Windows, Android and iPhone, or run the server yourself." />
</svelte:head>

<div class="prose">
  <h1>Download</h1>
  {#if assets.length}
    <p class="fine">Release {tag}. <a href="https://github.com/{repo}/releases/download/{tag}/SHA256SUMS">SHA-256 sums</a>, <a href="https://github.com/{repo}/releases/tag/{tag}">all files</a>.</p>
    <ul class="dl">
      {#each sorted as a}
        <li data-kind={a.kind}>
          <a href={a.url} title={a.sha256 ? 'sha256 ' + a.sha256 : a.name}>
            <svg viewBox={icons[a.kind === 'exe7' ? 'exe' : a.kind]?.viewBox} width="20" height="20" fill="currentColor" aria-hidden="true"><path d={icons[a.kind === 'exe7' ? 'exe' : a.kind]?.d} /></svg>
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
    <li>Fedora: <code>sudo dnf install ./kokogram-*.rpm</code></li>
    <li>AppImage: <code>chmod +x kokogram-x86_64.AppImage && ./kokogram-x86_64.AppImage</code></li>
    <li>Flatpak: <code>flatpak install --user kokogram-x86_64.flatpak</code></li>
    <li>Arch: save a PKGBUILD as <code>PKGBUILD</code> in an empty folder, run <code>makepkg -si</code>. Not on the AUR.</li>
    <li>iPhone: needs iOS 12 or newer. The .ipa is not signed, so iOS will not install it as is. Use TrollStore, a jailbreak, or sign it yourself with a sideloader. Built in CI, never run on a device.</li>
    <li>Windows 7, 8.1, Server 2012 R2: use the Windows 7, 8.1 installer. It is a separate build for old Windows. Windows 10 and newer use the regular installer.</li>
    <li>Windows: run the installer. It adds a Start menu entry and an optional desktop shortcut. Not code signed, so SmartScreen may warn.</li>
  </ul>
  <p class="fine">Linux packages add kokogram to the app menu. The tray icon needs a StatusNotifier host: KDE has one, GNOME needs the AppIndicator extension.</p>
  <h2>Build from source</h2>
  <p>You need Rust stable and a C compiler.</p>
  <pre><code>git clone {repoUrl || '<repository url>'}
cd kokogram
cargo build --release -p kokogram-server -p kokogram-client</code></pre>
  <p>The binaries are in <code>target/release</code>. <a href="/docs/self-hosting">Self-hosting guide</a>.</p>
</div>
