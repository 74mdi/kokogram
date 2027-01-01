// The words under a message this browser is still holding, in one place so they cannot drift from the other two clients'
// and so a test can assert them without a browser. The order is the same everywhere: a refusal, then a reason the engine
// recorded, then this store's record of a preparation, then the link. A reason outranks the record because a reason means
// the engine knows who the row waits for, so "this will go when X opens Kokogram on a device" is a promise it can keep.
export const SENDING = 'sending';
export const REFUSED = 'not sent, tap to try again';
export const WAITING = 'waiting';
export const WAITING_FOR_LINK = 'waiting for the connection';
export const UNPREPARED = 'could not confirm it was prepared';

export type PendingState = 'refused' | 'waiting' | 'unprepared' | 'waiting-for-link' | 'sending';

export function pendingState(failed: boolean, reason: string | undefined, waitingForLink: boolean, prep: string | undefined): PendingState {
  if (failed) return 'refused';
  if (reason) return 'waiting';
  if (prep === 'unprepared') return 'unprepared';
  if (waitingForLink) return 'waiting-for-link';
  return 'sending';
}

/** What the row says for a state. The waiting row's sentence carries its reason, as it does on iOS. */
export function pendingWords(state: PendingState, reason?: string): string {
  switch (state) {
    case 'refused':
      return REFUSED;
    case 'waiting':
      return `${WAITING} · ${reason ?? ''}`;
    case 'unprepared':
      return UNPREPARED;
    case 'waiting-for-link':
      return WAITING_FOR_LINK;
    default:
      return SENDING;
  }
}
