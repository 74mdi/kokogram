/** Unread count on the app icon (where supported) and in the tab title. */
export function setBadge(n: number): void {
  document.title = n > 0 ? `(${n > 99 ? '99+' : n}) Kokogram` : 'Kokogram';
  const nav = navigator as Navigator & { setAppBadge?: (n: number) => Promise<void>; clearAppBadge?: () => Promise<void> };
  if (n > 0) void nav.setAppBadge?.(n).catch(() => {});
  else void nav.clearAppBadge?.().catch(() => {});
}
