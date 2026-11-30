// Web Push subscription and the unread badge. Nothing here runs until the user turns it on.
import type { Api } from './api';

export function pushSupported(): boolean {
  return typeof navigator !== 'undefined' && 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
}

export function b64urlToBytes(s: string): Uint8Array<ArrayBuffer> {
  const pad = '='.repeat((4 - (s.length % 4)) % 4);
  const bin = atob((s + pad).replace(/-/g, '+').replace(/_/g, '/'));
  const out = new Uint8Array(new ArrayBuffer(bin.length));
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function bytesToB64url(b: ArrayBuffer | null): string {
  if (!b) return '';
  let s = '';
  for (const x of new Uint8Array(b)) s += String.fromCharCode(x);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

export async function pushState(): Promise<'unsupported' | 'denied' | 'on' | 'off'> {
  if (!pushSupported()) return 'unsupported';
  if (Notification.permission === 'denied') return 'denied';
  const reg = await navigator.serviceWorker.getRegistration();
  return (await reg?.pushManager.getSubscription()) ? 'on' : 'off';
}

/** Returns an error message, or null on success. */
export async function enablePush(api: Api): Promise<string | null> {
  if (!pushSupported()) return "This browser doesn't support push notifications.";
  let key: string;
  try {
    key = (await api.pushKey()).key;
  } catch {
    return 'This server has push turned off.';
  }
  if ((await Notification.requestPermission()) !== 'granted') return 'Notifications were not allowed.';
  const reg = await navigator.serviceWorker.ready;
  const sub = await reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: b64urlToBytes(key) });
  await api.pushAdd({ kind: 'webpush', endpoint: sub.endpoint, p256dh: bytesToB64url(sub.getKey('p256dh')), auth: bytesToB64url(sub.getKey('auth')) });
  return null;
}

export async function disablePush(api: Api): Promise<void> {
  const reg = await navigator.serviceWorker.getRegistration();
  const sub = await reg?.pushManager.getSubscription();
  if (!sub) return;
  try {
    await api.pushRemove(sub.endpoint);
  } finally {
    await sub.unsubscribe();
  }
}

/** Unread count on the app icon (where supported) and in the tab title. */
export function setBadge(n: number): void {
  document.title = n > 0 ? `(${n > 99 ? '99+' : n}) Kokogram` : 'Kokogram';
  const nav = navigator as Navigator & { setAppBadge?: (n: number) => Promise<void>; clearAppBadge?: () => Promise<void> };
  if (n > 0) void nav.setAppBadge?.(n).catch(() => {});
  else void nav.clearAppBadge?.().catch(() => {});
}
