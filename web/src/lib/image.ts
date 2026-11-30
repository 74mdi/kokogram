// Turns a picked file into something that fits in a sealed message: scaled down, re-encoded (which also drops EXIF and
// location data), and small enough for the 1.7 MB envelope. Browser only; the engine takes the finished Img.
import type { Img } from './e2e';
import { AVATAR_MAX_BYTES, AVATAR_SIDE } from './rules';

const MAX_SIDE = 1280;
/** A send seals the picture once per device and the server takes 6 MB per send, so aim well under the 800 KB the format allows. */
const TARGET_BYTES = 400_000;

function b64(bytes: Uint8Array): string {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}

const blobOf = (c: HTMLCanvasElement, type: string, q: number) => new Promise<Blob | null>((r) => c.toBlob(r, type, q));

export async function prepareImage(file: File): Promise<Img> {
  if (!file.type.startsWith('image/')) throw new Error('Pick a picture.');
  let bmp: ImageBitmap;
  try {
    bmp = await createImageBitmap(file);
  } catch {
    throw new Error('This browser cannot open that picture.');
  }
  const k = Math.min(1, MAX_SIDE / Math.max(bmp.width, bmp.height));
  const w = Math.max(1, Math.round(bmp.width * k));
  const h = Math.max(1, Math.round(bmp.height * k));
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  c.getContext('2d')!.drawImage(bmp, 0, 0, w, h);
  bmp.close();
  // WebP where the browser writes it, JPEG otherwise. Lower the quality until it fits.
  for (const type of ['image/webp', 'image/jpeg']) {
    for (const q of [0.85, 0.7, 0.55, 0.4]) {
      const b = await blobOf(c, type, q);
      if (!b || b.type !== type) break;
      if (b.size <= TARGET_BYTES) return { mime: type, data: b64(new Uint8Array(await b.arrayBuffer())), w, h };
    }
  }
  throw new Error('That picture is too detailed to send. Try a smaller one.');
}

/** A profile picture: the middle square of the file at 128 px, as WebP or JPEG under 40 KB. */
export async function prepareAvatar(file: File): Promise<Img> {
  if (!file.type.startsWith('image/')) throw new Error('Pick a picture.');
  let bmp: ImageBitmap;
  try {
    bmp = await createImageBitmap(file);
  } catch {
    throw new Error('This browser cannot open that picture.');
  }
  const c = document.createElement('canvas');
  c.width = c.height = AVATAR_SIDE;
  const side = Math.min(bmp.width, bmp.height);
  c.getContext('2d')!.drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, AVATAR_SIDE, AVATAR_SIDE);
  bmp.close();
  for (const type of ['image/webp', 'image/jpeg']) {
    for (const q of [0.85, 0.7, 0.5, 0.35]) {
      const b = await blobOf(c, type, q);
      if (!b || b.type !== type) break;
      if (b.size <= AVATAR_MAX_BYTES) return { mime: type, data: b64(new Uint8Array(await b.arrayBuffer())), w: AVATAR_SIDE, h: AVATAR_SIDE };
    }
  }
  throw new Error('That picture is too detailed for a profile picture.');
}
