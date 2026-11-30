// Appearance settings: theme, accent color, control shape.
// Synced per account (the server stores just these three values, last write wins) and cached in
// localStorage so the app looks right before the network answers. Applied as overrides on the root
// element; the token sheet stays the source of the defaults.

import { migrateLocalStorage } from './legacy';

migrateLocalStorage();

export type Theme = 'system' | 'light' | 'dark' | 'amoled' | 'contrast';
export type Shape = 'rounded' | 'sharp' | 'pill';
export type Ui = { theme: Theme; accent: string; shape: Shape };

export const KEY = 'kokogram.ui';
export const DEFAULTS: Ui = { theme: 'system', accent: '', shape: 'sharp' };
export const THEMES: Theme[] = ['system', 'light', 'dark', 'amoled', 'contrast'];
export const SHAPES: Shape[] = ['rounded', 'sharp', 'pill'];

const RADII: Record<Shape, Record<string, string>> = {
  rounded: {},
  sharp: { '--r-sm': '3px', '--r-md': '5px', '--r-lg': '10px', '--r-row': '4px' },
  pill: { '--r-sm': '16px', '--r-md': '22px', '--r-lg': '30px', '--r-row': '18px' },
};

export function load(from: string | null): Ui {
  try {
    const p = JSON.parse(from ?? '{}');
    return {
      theme: (THEMES as string[]).includes(p.theme) ? p.theme : 'system',
      accent: /^#[0-9a-f]{6}$/i.test(p.accent ?? '') ? p.accent.toLowerCase() : '',
      shape: (SHAPES as string[]).includes(p.shape) ? p.shape : 'sharp',
    };
  } catch {
    return { ...DEFAULTS };
  }
}

/// Text color that stays readable on top of the accent.
export function onAccent(hex: string): string {
  const n = parseInt(hex.slice(1), 16);
  const lum = (0.299 * ((n >> 16) & 255) + 0.587 * ((n >> 8) & 255) + 0.114 * (n & 255)) / 255;
  return lum > 0.55 ? '#0b0b0b' : '#ffffff';
}

export const ui: Ui = $state(typeof localStorage === 'undefined' ? { ...DEFAULTS } : load(localStorage.getItem(KEY)));

const ALL_PROPS = ['--r-sm', '--r-md', '--r-lg', '--r-row', '--accent', '--on-accent', '--highlight'];

/// Applies the current settings to the root element and saves them.
export function apply() {
  const root = document.documentElement;
  if (ui.theme === 'system') delete root.dataset.theme;
  else root.dataset.theme = ui.theme;
  for (const p of ALL_PROPS) root.style.removeProperty(p);
  for (const [k, v] of Object.entries(RADII[ui.shape])) root.style.setProperty(k, v);
  if (ui.accent) {
    root.style.setProperty('--accent', ui.accent);
    root.style.setProperty('--on-accent', onAccent(ui.accent));
    root.style.setProperty('--highlight', `color-mix(in srgb, ${ui.accent} 22%, var(--surface))`);
  }
  try {
    localStorage.setItem(KEY, JSON.stringify(ui));
  } catch {
    // private mode: the override still holds for this session
  }
}

let pusher: ((u: Ui) => void) | null = null;
let timer: ReturnType<typeof setTimeout> | undefined;

/// The store registers how to save settings on the account.
export function setPusher(f: ((u: Ui) => void) | null) {
  pusher = f;
}

/// A change made on this device: apply, cache, and send to the account (debounced so a color drag is one request).
export function commit() {
  apply();
  clearTimeout(timer);
  timer = setTimeout(() => pusher?.({ ...ui }), 400);
}

export function same(a: Ui, b: Ui): boolean {
  return a.theme === b.theme && a.accent === b.accent && a.shape === b.shape;
}

/// A value read from the account replaces the local one (last write wins). Nothing is sent back.
export function adopt(remote: unknown) {
  const r = load(JSON.stringify(remote));
  if (same(r, ui)) return false;
  Object.assign(ui, r);
  apply();
  return true;
}

export const isDefault = (u: Ui) => same(u, DEFAULTS);
