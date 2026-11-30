import { describe, expect, it } from 'vitest';
import { checksums, toAssets } from './releases';

const h = 'a'.repeat(64);
describe('releases', () => {
  it('reads sha256sum output, with or without the binary marker', () => {
    expect(checksums(`${h}  kokogram.deb\n${'B'.repeat(64)} *kokogram.tar.gz\nnot a line`)).toEqual({ 'kokogram.deb': h, 'kokogram.tar.gz': 'b'.repeat(64) });
  });
  it('lists packages only and attaches their checksum', () => {
    const f = (name: string) => ({ name, browser_download_url: `https://x/${name}`, size: 1 });
    const out = toAssets(['kokogram_0.1.0_amd64.deb', 'kokogram-client-linux-x86_64', 'kokogram-0.1.0-linux-x86_64.tar.gz', 'kokogram-0.1.0-1.x86_64.rpm', 'kokogram-0.1.0-x86_64.AppImage', 'kokogram-0.1.0-x86_64.flatpak', 'kokogram-0.1.0-ios12-unsigned.ipa', 'kokogram-0.1.0-android-arm64.apk', 'SHA256SUMS'].map(f), { 'kokogram_0.1.0_amd64.deb': h });
    expect(out.map((a) => a.kind)).toEqual(['deb', 'rpm', 'appimage', 'flatpak', 'ipa', 'apk']);
    expect(out[0]!.sha256).toBe(h);
    expect(out[1]!.sha256).toBeNull();
    expect(out.some((a) => a.name.endsWith('.tar.gz'))).toBe(false);
  });
});
