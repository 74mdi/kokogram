import { describe, expect, it } from 'vitest';
import { NOTIFY_DEFAULTS, loadNotify, noteWanted, notifyText } from './notify';

describe('notification settings', () => {
  it('falls back to defaults on missing or broken input', () => {
    expect(loadNotify(null)).toEqual(NOTIFY_DEFAULTS);
    expect(loadNotify('not json')).toEqual(NOTIFY_DEFAULTS);
  });
  it('keeps what was saved', () => {
    expect(loadNotify('{"on":false,"hide":true}')).toEqual({ on: false, hide: true });
    expect(loadNotify('{"on":true}')).toEqual({ on: true, hide: false });
  });
});

describe('what an alert says', () => {
  it('carries the sender and the message, cut the way the desktop cuts them', () => {
    expect(notifyText('sam', 'are you there?', false)).toEqual({ title: 'sam', body: 'are you there?' });
    expect(notifyText('s'.repeat(100), 'b'.repeat(300), false)).toEqual({ title: 's'.repeat(80), body: 'b'.repeat(200) });
  });
  it('cuts by code point, so a name of emoji is not cut in half', () => {
    const long = '🙂'.repeat(90);
    expect([...notifyText(long, '', false).title].length).toBe(80);
  });
  it('says nothing private when hiding is on', () => {
    expect(notifyText('sam', 'the code is 1234', true)).toEqual({ title: 'New message', body: '' });
  });
});

describe('when an alert is wanted', () => {
  const hidden = { direct: true, muted: false, permission: 'granted', visibility: 'hidden' } as const;
  const prefs = { on: true, hide: false };

  it('alerts for a message in another chat while the tab is in the background', () => {
    expect(noteWanted(prefs, { ...hidden })).toBe(true);
  });
  it('stays quiet in front of the person, where the row and the count already say it', () => {
    expect(noteWanted(prefs, { ...hidden, visibility: 'visible' })).toBe(false);
  });
  it('stays quiet for a muted chat, for the note to self, and when turned off', () => {
    expect(noteWanted(prefs, { ...hidden, muted: true })).toBe(false);
    expect(noteWanted(prefs, { ...hidden, direct: false })).toBe(false);
    expect(noteWanted({ ...prefs, on: false }, { ...hidden })).toBe(false);
  });
  it('stays quiet when this browser was never allowed to notify', () => {
    expect(noteWanted(prefs, { ...hidden, permission: 'default' })).toBe(false);
    expect(noteWanted(prefs, { ...hidden, permission: 'denied' })).toBe(false);
  });
});
