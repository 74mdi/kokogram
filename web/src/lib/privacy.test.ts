import { describe, expect, it } from 'vitest';
import { askRefusal, deviceOnly, PRIVACY_OFF, privacyLine, reverted, saveRefusal } from './privacy';

describe('the privacy switches', () => {
  it("never draw a failed ask as the account's answer", () => {
    const why = askRefusal(new Error('the server could not be reached'));
    expect(privacyLine(false, why)).toEqual({ kind: 'failed', why });
    // A list from an earlier answer does not make a failed ask into an answer.
    expect(privacyLine(true, why)).toEqual({ kind: 'failed', why });
  });

  it('says it is asking until an answer arrives', () => {
    expect(privacyLine(false, null)).toEqual({ kind: 'asking' });
    expect(privacyLine(true, null)).toEqual({ kind: 'known' });
  });

  it('starts off, so a tab that has not been told tells nobody anything', () => {
    expect(PRIVACY_OFF).toEqual({ presence: false, read_receipts: false, typing: false });
  });

  it('says a save did not take, in the same words as the desktop', () => {
    expect(saveRefusal(new Error('the server could not be reached'))).toBe('these settings did not change: the server could not be reached');
    expect(askRefusal(new Error('the server could not be reached'))).toBe('could not ask the server which settings this account has: the server could not be reached');
    expect(saveRefusal('nonsense')).toBe('these settings did not change: the server could not be reached');
  });

  it('puts the switches back where they were when a save did not take', () => {
    const before = { presence: true, read_receipts: false, typing: true };
    const back = reverted(before);
    expect(back).toEqual(before);
    expect(back).not.toBe(before);
  });

  it('says an appearance change stayed on this device, in the desktop\'s words', () => {
    expect(deviceOnly(new Error('the server could not be reached'))).toBe('this change is on this device only: the server could not be reached');
    expect(deviceOnly('nonsense')).toBe('this change is on this device only: the server could not be reached');
  });
});
