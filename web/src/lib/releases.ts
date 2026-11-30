export type Asset = { kind: string; name: string; url: string; size: number; sha256: string | null };
type GhAsset = { name: string; browser_download_url: string; size: number };

/** Which download-page row a release file belongs to. Raw binaries are not listed. */
const kinds: [string, RegExp][] = [
  ['flatpak', /\.flatpak$/], ['deb', /\.deb$/], ['rpm', /\.rpm$/], ['arch', /PKGBUILD|\.pkg\.tar\./],
  ['appimage', /\.AppImage$/], ['exe7', /setup-windows7.*\.exe$/], ['exe', /setup-windows-.*\.exe$/], ['apk', /\.apk$/], ['ipa', /\.ipa$/]
];

export function checksums(text: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const line of text.split('\n')) {
    const m = line.trim().match(/^([a-f0-9]{64})\s+\*?(.+)$/i);
    if (m) out[m[2]!] = m[1]!.toLowerCase();
  }
  return out;
}

export function toAssets(files: GhAsset[], sums: Record<string, string>): Asset[] {
  const out: Asset[] = [];
  for (const f of files) {
    const k = kinds.find(([, re]) => re.test(f.name));
    if (k) out.push({ kind: k[0], name: f.name, url: f.browser_download_url, size: f.size, sha256: sums[f.name] ?? null });
  }
  return out;
}

/** Asks GitHub for the newest release, so the page is right without a redeploy. Throws when GitHub can't be reached. */
export async function latest(repo: string): Promise<{ tag: string; assets: Asset[] } | null> {
  const res = await fetch(`https://api.github.com/repos/${repo}/releases/latest`, { headers: { accept: 'application/vnd.github+json' } });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`GitHub answered ${res.status}`);
  const rel = (await res.json()) as { tag_name: string; assets: GhAsset[] };
  const file = rel.assets.find((a) => /sha256/i.test(a.name));
  let sums: Record<string, string> = {};
  if (file) {
    try {
      const r = await fetch(file.browser_download_url);
      if (r.ok) sums = checksums(await r.text());
    } catch {
      // Without the checksum file the rows still show, just without a sum.
    }
  }
  return { tag: rel.tag_name, assets: toAssets(rel.assets, sums) };
}
