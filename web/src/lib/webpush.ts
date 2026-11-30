// Browser side of Web Push. The server sends a content-free nudge; the service worker shows a generic notification.
import { store } from './store.svelte';

export const pushSupported = () => typeof window !== 'undefined' && 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;

async function reg() {
  return navigator.serviceWorker.ready;
}

export async function pushEnabled(): Promise<boolean> {
  if (!pushSupported() || Notification.permission !== 'granted') return false;
  return (await (await reg()).pushManager.getSubscription()) !== null;
}

function key(b64: string): Uint8Array<ArrayBuffer> {
  const bin = atob(b64.replace(/-/g, '+').replace(/_/g, '/'));
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

function b64url(b: ArrayBuffer): string {
  let s = '';
  for (const x of new Uint8Array(b)) s += String.fromCharCode(x);
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

export async function enablePush(): Promise<void> {
  if ((await Notification.requestPermission()) !== 'granted') throw new Error('Notifications are blocked for this site.');
  const r = await reg();
  const sub = (await r.pushManager.getSubscription()) ?? (await r.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: key((await store.pushKey()).key) }));
  const p256dh = sub.getKey('p256dh');
  const auth = sub.getKey('auth');
  if (!p256dh || !auth) throw new Error('The browser gave no push keys.');
  await store.pushAdd({ kind: 'webpush', endpoint: sub.endpoint, p256dh: b64url(p256dh), auth: b64url(auth) });
}

export async function disablePush(): Promise<void> {
  const sub = await (await reg()).pushManager.getSubscription();
  if (!sub) return;
  await store.pushRemove(sub.endpoint).catch(() => {});
  await sub.unsubscribe();
}
