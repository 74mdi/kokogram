// Writes src/lib/releases.json at build time from GitHub releases. Never called at runtime.
// GITHUB_TOKEN, when set, lifts the anonymous rate limit of 60 requests an hour.
// KOKOGRAM_REPO=owner/name selects the repository (default 74mdi/kokogram). Without a published release the manifest is empty.
// The download page also asks GitHub at load time, so this list is only the starting point.
import { writeFileSync } from 'node:fs';
const out = new URL('../src/lib/releases.json', import.meta.url);
const repo = process.env.KOKOGRAM_REPO ?? '74mdi/kokogram';
const empty = { repo: repo ?? null, tag: null, assets: [] };
const res = await fetch(`https://api.github.com/repos/${repo}/releases/latest`, { headers: { accept: 'application/vnd.github+json', ...(process.env.GITHUB_TOKEN ? { authorization: `Bearer ${process.env.GITHUB_TOKEN}` } : {}) } });
// 404 means no release yet. 403 and 429 mean the anonymous rate limit, common on shared CI runners; the page asks GitHub itself at load time, so an empty manifest is a safe start.
if (res.status === 404 || res.status === 403 || res.status === 429) {
  writeFileSync(out, JSON.stringify(empty, null, 2) + '\n');
  console.log(res.status === 404 ? 'releases: no release published, manifest empty' : `releases: GitHub answered ${res.status}, manifest left empty`);
  process.exit(0);
}
if (!res.ok) {
  console.error(`releases: GitHub answered ${res.status}`);
  process.exit(1);
}
const rel = await res.json();
const kinds = [
  ['flatpak', /\.flatpak$/], ['deb', /\.deb$/], ['rpm', /\.rpm$/], ['arch', /PKGBUILD|\.pkg\.tar\./],
  ['appimage', /\.AppImage$/], ['exe7', /setup-windows7.*\.exe$/], ['exe', /setup-windows-.*\.exe$/], ['apk', /\.apk$/], ['ipa', /\.ipa$/]
];
const sums = rel.assets.find((a) => /sha256/i.test(a.name));
const checks = {};
if (sums) {
  const text = await (await fetch(sums.browser_download_url)).text();
  for (const line of text.split('\n')) {
    const m = line.trim().match(/^([a-f0-9]{64})\s+\*?(.+)$/i);
    if (m) checks[m[2]] = m[1].toLowerCase();
  }
}
const assets = [];
for (const a of rel.assets) {
  const k = kinds.find(([, re]) => re.test(a.name));
  if (k) assets.push({ kind: k[0], name: a.name, url: a.browser_download_url, size: a.size, sha256: checks[a.name] ?? null });
}
writeFileSync(out, JSON.stringify({ repo, tag: rel.tag_name, assets }, null, 2) + '\n');
console.log(`releases: ${rel.tag_name}, ${assets.length} packages`);
