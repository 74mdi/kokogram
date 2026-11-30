// The recovery phrase: 12 words that sign you back in when the password is lost. The words, the checksum and the
// verifier come from the Rust crate (the same code the desktop and phone apps run). The server only ever gets the verifier.
import { normalizeRecoveryPhrase, recoveryPhraseFromEntropy, recoveryVerifier } from './wasm/kokogram_crypto';

export function newPhrase(): string {
  return recoveryPhraseFromEntropy(crypto.getRandomValues(new Uint8Array(16)));
}

/** The phrase in its canonical form, or null when it is not 12 known words with a good checksum. */
export function cleanPhrase(raw: string): string | null {
  try {
    return normalizeRecoveryPhrase(raw);
  } catch {
    return null;
  }
}

export const verifier = (phrase: string): string => recoveryVerifier(phrase);
