import { describe, expect, it } from 'vitest';
import { pendingState, pendingWords, REFUSED, SENDING, UNPREPARED, WAITING, WAITING_FOR_LINK } from './pending';

// The words, pinned character for character against the two native clients: a store that agrees in structure and differs in a
// comma is the failure the rule exists to prevent.
describe('the words under a held message', () => {
  it('are the ones the other clients use', () => {
    expect(SENDING).toBe('sending');
    expect(REFUSED).toBe('not sent, tap to try again');
    expect(WAITING).toBe('waiting');
    expect(WAITING_FOR_LINK).toBe('waiting for the connection');
    expect(UNPREPARED).toBe('could not confirm it was prepared');
  });

  // The order, with both facts present each time, so a reordering goes red rather than quietly passing.
  it('decides in the order every client uses', () => {
    expect(pendingState(true, 'a reason', true, 'unprepared')).toBe('refused');
    expect(pendingState(false, 'a reason', false, 'unprepared')).toBe('waiting');
    expect(pendingState(false, undefined, true, 'unprepared')).toBe('unprepared');
    expect(pendingState(false, undefined, true, 'unknown')).toBe('waiting-for-link');
    expect(pendingState(false, undefined, false, 'prepared')).toBe('sending');
  });

  it('says who it is waiting for, in the same words as iOS', () => {
    expect(pendingWords('waiting', 'this will go when alice opens Kokogram on a device')).toBe(
      'waiting · this will go when alice opens Kokogram on a device',
    );
    expect(pendingWords('unprepared')).toBe('could not confirm it was prepared');
  });
});
