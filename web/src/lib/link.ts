// What the connection line says. Kept out of the component so the rule can be tested without a browser.
import type { LinkState } from './connection';

/**
 * The words next to the dot. It never claims a send that is not waiting: "sending later" with an empty outbox is the app
 * saying it is doing work it is not, and the person reading it has no way to tell that nothing is actually queued.
 */
export function linkText(link: LinkState, queued: number): string {
  if (link === 'connecting') return 'connecting';
  if (link === 'auth') return 'sign in again';
  if (link === 'offline') return queued > 0 ? 'offline, sending later' : 'offline';
  if (link === 'reconnecting') return queued > 0 ? 'reconnecting, sending later' : 'reconnecting';
  return '';
}
