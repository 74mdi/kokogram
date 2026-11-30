/** Profile-free identity. Same algorithm as kokogram-ui/src/identity.rs and the gallery, so a name looks the same everywhere. */
function fnv(s: string): number {
  let h = 2166136261;
  for (const c of s) {
    h = (h ^ c.codePointAt(0)!) >>> 0;
    h = Math.imul(h, 16777619) >>> 0;
  }
  return h;
}

export function slot(name: string): { glyph: number; color: number } {
  const h = fnv(name.toLowerCase());
  const mixed = Math.imul((h ^ (h >>> 15)) >>> 0, 2246822519) >>> 16;
  return { glyph: h % 8, color: mixed % 12 };
}


