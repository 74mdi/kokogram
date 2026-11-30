/** Side panel sizes and open state. Saved per device. Widths are clamped so the message column always keeps room. */
const KEY = 'kokogram.panels';
const MIN = 140;
const MAX = 360;
const MSG_MIN = 320;
const RAIL = 56;
const GRIP = 6;
const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

class Panels {
  listW = $state(232);
  membersW = $state(216);
  listOpen = $state(true);
  membersOpen = $state(true);

  constructor() {
    if (typeof localStorage === 'undefined') return;
    try {
      const v = JSON.parse(localStorage.getItem(KEY) ?? '{}');
      if (typeof v.listW === 'number') this.listW = clamp(v.listW, MIN, MAX);
      if (typeof v.membersW === 'number') this.membersW = clamp(v.membersW, MIN, MAX);
      if (typeof v.listOpen === 'boolean') this.listOpen = v.listOpen;
      if (typeof v.membersOpen === 'boolean') this.membersOpen = v.membersOpen;
    } catch {
      /* ignore a bad value */
    }
  }

  save() {
    try {
      localStorage.setItem(KEY, JSON.stringify({ listW: this.listW, membersW: this.membersW, listOpen: this.listOpen, membersOpen: this.membersOpen }));
    } catch {
      /* private mode */
    }
  }

  /** Effective widths for this viewport. Phones use the drawer instead, so only the rail and the messages. */
  widths(vw: number, hasServer: boolean): { list: number; members: number } {
    if (vw <= 760) return { list: 0, members: 0 };
    let list = this.listOpen ? this.listW : 0;
    let members = hasServer && this.membersOpen ? this.membersW : 0;
    let room = vw - RAIL - MSG_MIN - (list ? GRIP : 0) - (members ? GRIP : 0);
    if (list + members > room) {
      // Shrink the members panel first, then the channels panel, never below MIN; then drop members.
      members = members ? Math.max(MIN, room - list) : 0;
      if (list + members > room) list = list ? Math.max(MIN, room - members) : 0;
      if (list + members > room) members = 0;
      if (list > room) list = 0;
    }
    return { list, members };
  }

  columns(vw: number, hasServer: boolean): string {
    if (vw <= 760) return `${RAIL}px minmax(0,1fr)`;
    const w = this.widths(vw, hasServer);
    return `${RAIL}px ${w.list}px ${w.list ? GRIP + 'px' : '0px'} minmax(0,1fr)${w.members ? ` ${GRIP}px ${w.members}px` : ''}`;
  }
}

export const panels = new Panels();

export function startDrag(e: PointerEvent, which: 'list' | 'members') {
  e.preventDefault();
  const x0 = e.clientX;
  const w0 = which === 'list' ? panels.listW : panels.membersW;
  const el = e.currentTarget as HTMLElement;
  el.setPointerCapture(e.pointerId);
  const move = (ev: PointerEvent) => {
    const dx = ev.clientX - x0;
    const w = clamp(which === 'list' ? w0 + dx : w0 - dx, MIN, MAX);
    if (which === 'list') panels.listW = w;
    else panels.membersW = w;
  };
  const up = () => {
    el.removeEventListener('pointermove', move);
    el.removeEventListener('pointerup', up);
    panels.save();
  };
  el.addEventListener('pointermove', move);
  el.addEventListener('pointerup', up);
}

export function nudge(e: KeyboardEvent, which: 'list' | 'members') {
  const step = e.shiftKey ? 32 : 8;
  const d = e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0;
  if (!d) return;
  e.preventDefault();
  if (which === 'list') panels.listW = clamp(panels.listW + d, MIN, MAX);
  else panels.membersW = clamp(panels.membersW - d, MIN, MAX);
  panels.save();
}
