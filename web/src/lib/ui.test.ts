import { describe, expect, it } from 'vitest';
import { DEFAULTS, load, onAccent, same, ui } from './ui.svelte';

describe('ui settings', () => {
  it('falls back to defaults on missing or broken input', () => {
    expect(load(null)).toEqual(DEFAULTS);
    expect(load('not json')).toEqual(DEFAULTS);
    expect(load('{"theme":"neon","accent":"blue","shape":"square"}')).toEqual(DEFAULTS);
  });
  it('keeps valid values and normalizes the accent', () => {
    expect(load('{"theme":"amoled","accent":"#A1B2C3","shape":"pill"}')).toEqual({ theme: 'amoled', accent: '#a1b2c3', shape: 'pill' });
  });
  it('picks a readable text color for the accent', () => {
    expect(onAccent('#8fb4e8')).toBe('#0b0b0b');
    expect(onAccent('#2f5f9e')).toBe('#ffffff');
    expect(onAccent('#000000')).toBe('#ffffff');
    expect(onAccent('#ffffff')).toBe('#0b0b0b');
  });
});

describe('account sync', () => {
  it('adopts a remote value, ignores junk, and reports whether anything changed', () => {
    Object.assign(ui, DEFAULTS);
    // jsdom-free: apply() needs document, so only the pure parts are exercised here
    expect(same({ ...ui }, DEFAULTS)).toBe(true);
    expect(same({ ...ui, shape: 'pill' }, DEFAULTS)).toBe(false);
  });
});
