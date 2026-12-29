// Alerts from a tab that is in the background. Unlike Web Push (webpush.ts) nothing here leaves the
// machine: this browser draws the alert from state the device already holds, so it can carry the sender
// and the message the way the desktop's notifier does. The text rules mirror
// kokogram-platform::notify::text so the two clients say the same thing about the same message.

export type NotifyPrefs = { on: boolean; hide: boolean };

export const NOTIFY_KEY = 'kokogram.notify';
export const NOTIFY_DEFAULTS: NotifyPrefs = { on: true, hide: false };

export function loadNotify(from: string | null): NotifyPrefs {
  try {
    const p = JSON.parse(from ?? '{}') as Partial<NotifyPrefs>;
    return { on: p.on !== false, hide: p.hide === true };
  } catch {
    return { ...NOTIFY_DEFAULTS };
  }
}

/** Saves the settings. A browser in private mode refuses the write; the choice still holds for this session. */
export function saveNotify(p: NotifyPrefs): void {
  try {
    localStorage.setItem(NOTIFY_KEY, JSON.stringify(p));
  } catch {
    /* private mode */
  }
}

/** What to show. With `hide` neither the sender nor the message appears. Counts code points, like the desktop. */
export function notifyText(author: string, body: string, hide: boolean): { title: string; body: string } {
  if (hide) return { title: 'New message', body: '' };
  const take = (s: string, n: number) => [...s].slice(0, n).join('');
  return { title: take(author, 80), body: take(body, 200) };
}

export const noteSupported = () => typeof window !== 'undefined' && 'Notification' in window;

/**
 * Whether a message deserves an alert, given the settings and where the person is looking. Muting is not asked about
 * here: the engine raises no notification for a muted chat at all (engine.ts, next to the event it guards), which is
 * where the core decides it too. This function only answers what the alert would say.
 */
export function noteWanted(
  prefs: NotifyPrefs,
  w: { direct: boolean; permission: NotificationPermission; visibility: DocumentVisibilityState }
): boolean {
  if (!prefs.on || !w.direct) return false;
  if (w.permission !== 'granted') return false;
  // In front of them the row, the count in the title and the preview already say it.
  return w.visibility !== 'visible';
}

export type Note = { title: string; body: string; tag: string; onclick: () => void };

/** Asks this browser for one alert. False when the browser will not draw it. */
export function showNote(n: Note): boolean {
  if (!noteSupported() || Notification.permission !== 'granted') return false;
  try {
    const note = new Notification(n.title, { body: n.body, tag: n.tag, icon: '/icon-192.png' });
    note.onclick = () => {
      window.focus();
      note.close();
      n.onclick();
    };
    return true;
  } catch {
    return false;
  }
}
