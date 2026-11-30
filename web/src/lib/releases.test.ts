import { describe, expect, it } from 'vitest';
import { checksums, toAssets } from './releases';

const h = 'a'.repeat(64);
describe('releases', () => {
  it('reads sha256sum output, with or without the binary marker', () => {
    expect(checksums(`${h}  kokogram.deb\n${'B'.repeat(64)} *kokogram.rpm\nnot a line`)).toEqual({ 'kokogram.deb': h, 'kokogram.rpm': 'b'.repeat(64) });
  });
  it('lists packages only and attaches their checksum', () => {
    const f = (name: string) => ({ name, browser_download_url: `https://x/${name}`, size: 1 });
    const out = toAssets(['kokogram_0.4.0_amd64.deb', 'kokogram-client-linux-x86_64', 'kokogram-unsigned.ipa', 'kokogram-setup-windows-x64.exe', 'kokogram-setup-windows7-x64.exe', 'PKGBUILD-kokogram-bin', 'app-release.apk', 'SHA256SUMS'].map(f), { 'kokogram_0.4.0_amd64.deb': h });
    expect(out.map((a) => a.kind)).toEqual(['deb', 'ipa', 'exe', 'exe7', 'arch', 'apk']);
    expect(out[0]!.sha256).toBe(h);
    expect(out[1]!.sha256).toBeNull();
  });
});
