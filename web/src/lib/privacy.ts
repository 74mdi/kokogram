// The account's three privacy settings: what the switches say, and what they say when the account could not be asked.
// The desktop's `privacy_line` is the same rule, and these sentences are the same sentences.

export type Privacy = { presence: boolean; read_receipts: boolean; typing: boolean };

/** Off until the account says otherwise: a tab that has not been told may not tell the other person you are typing. */
export const PRIVACY_OFF: Privacy = { presence: false, read_receipts: false, typing: false };

export type PrivacyLine = { kind: 'failed'; why: string } | { kind: 'asking' } | { kind: 'known' };

/** What the switches can say about the values under them. A failed ask never reads as the account's own answer. */
export function privacyLine(known: boolean, error: string | null): PrivacyLine {
  if (error) return { kind: 'failed', why: error };
  if (!known) return { kind: 'asking' };
  return { kind: 'known' };
}

const reason = (e: unknown): string => (e instanceof Error && e.message ? e.message : 'the server could not be reached');

export const askRefusal = (e: unknown): string => 'could not ask the server which settings this account has: ' + reason(e);
export const saveRefusal = (e: unknown): string => 'these settings did not change: ' + reason(e);

/** The switches go back to what the account still has when a save did not take. */
export const reverted = (before: Privacy): Privacy => ({ ...before });

/** An appearance change the account did not take. The line under those controls promises the other devices follow. */
export const deviceOnly = (e: unknown): string => 'this change is on this device only: ' + reason(e);
