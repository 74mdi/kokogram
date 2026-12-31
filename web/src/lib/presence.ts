// What the app is allowed to say about whether someone else is around.
import type { LinkState } from './connection';

/** The dot beside a person's name, or null for no dot at all. */
export type Presence = 'here' | 'you-offline' | null;

/**
 * Mirrors the phone's rule (android Chat.kt, presenceDot). With no connection this browser knows nothing about anyone
 * else: everyone it lists would be drawn offline, which is a claim about them made out of our own silence. "you-offline"
 * is a fact about this device instead, and where nothing is known nothing is drawn, because a dot that means nothing is
 * worse than no dot.
 */
export function presenceDot(link: LinkState, isDm: boolean, peerOnline: boolean): Presence {
  if (link !== 'online') return 'you-offline';
  return isDm && peerOnline ? 'here' : null;
}

/**
 * The same rule in words, for a profile: it says what this client actually knows.
 *
 * "You are offline" is a claim about this device, and while the link is being rechecked it may still be alive - the same
 * reason the dot does not go straight from online to offline. So that state names the recheck instead of asserting
 * something the app cannot back, and the rest keep the sentence they had.
 */
export function presenceWords(link: LinkState, online: boolean): string {
  if (link === 'reconnecting') return 'reconnecting, so their presence cannot be checked';
  if (link !== 'online') return 'you are offline, so their presence cannot be checked';
  return online ? 'online now' : 'offline';
}
