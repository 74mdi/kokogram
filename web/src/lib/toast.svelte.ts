// One small notice at a time, top left. It closes itself after 4 seconds and has a close button.
export const TOAST_MS = 4000;

class Toasts {
  message = $state('');
  /** Bumped on every show, so the same text twice restarts the timer and the leave animation. */
  serial = $state(0);
  private timer: ReturnType<typeof setTimeout> | undefined;

  show(message: string): void {
    this.message = message;
    this.serial++;
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.close(), TOAST_MS);
  }

  /** A failure, which stays until it is dismissed: a line that vanishes after four seconds leaves the person believing
   *  the thing happened. Same surface, no timer. */
  problem(message: string): void {
    clearTimeout(this.timer);
    this.message = message;
    this.serial++;
  }

  close(): void {
    clearTimeout(this.timer);
    this.message = '';
  }
}

export const toast = new Toasts();

/** Puts text on the clipboard and says so. Falls back to a hidden textarea where the clipboard API is blocked. */
export async function copyText(text: string, what = 'Copied'): Promise<boolean> {
  let ok = false;
  try {
    await navigator.clipboard.writeText(text);
    ok = true;
  } catch {
    const t = document.createElement('textarea');
    t.value = text;
    t.setAttribute('readonly', '');
    t.style.position = 'fixed';
    t.style.opacity = '0';
    document.body.appendChild(t);
    t.select();
    ok = document.execCommand('copy');
    t.remove();
  }
  toast.show(ok ? what : 'Could not copy. Select the text and copy it by hand.');
  return ok;
}
