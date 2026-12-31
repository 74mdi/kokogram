/**
 * What the app says when a message could not be put in the outbox.
 *
 * Measured with the outbox store refusing writes: the line above the composer read "QuotaExceededError", which is the
 * browser's name for the failure and not a sentence about anything a person did, and the words the person had typed were
 * gone from the composer with nothing saying they were never sent. A storage failure gets plain words; anything else
 * keeps its own message, because those already say what happened.
 */
export const NOT_SAVED = 'This browser could not save the message, so it was not sent.';

const STORAGE_FAILURES = ['QuotaExceededError', 'InvalidStateError', 'UnknownError', 'AbortError', 'DataError', 'VersionError'];

export function sendError(e: unknown): string {
  if (e instanceof DOMException && STORAGE_FAILURES.includes(e.name)) return NOT_SAVED;
  if (e instanceof Error && e.message) return e.message;
  return 'Could not send.';
}
