// The other devices on this account, and when to say something about them.
export type Device = { id: number; name: string; created: number; last_active: number; current: boolean };

/** Every device on the account except this one, oldest first. */
export function otherDevices(list: Device[]): Device[] {
  return list.filter((d) => !d.current).sort((a, b) => a.created - b.created);
}

/** Where the "you have been told" mark lives, per account, so a second device does not silence the first one's notice. */
export function deviceNoticeKey(username: string): string {
  return `kokogram.device-notice:${username}`;
}

/**
 * A message sent to a device that is gone is not copied to this one, and the server only keeps it for a while. A person
 * arriving on a new device is the one person who cannot find that out by looking, so they are told once - not on every
 * launch, and only while the account really does have another device.
 */
export function deviceNoticeWanted(others: Device[], alreadyTold: boolean): boolean {
  return others.length > 0 && !alreadyTold;
}

export const DEVICE_NOTICE =
  'Another device is signed in to this account. Messages sent to that device are not copied here, so if you no longer have it, some of them may never reach you.';

/**
 * What a client says when it cannot confirm its queue is sealed at rest. The same words as the desktop, Android and iOS
 * clients; silence when the queue is sealed is the correct signal, and it is what keeps the line meaningful.
 */
export const QUEUE_SEAL_NOTICE =
  'Kokogram could not seal the messages this device has not sent yet, so they are readable in its files. Sending or discarding them and opening the app again clears this.';

/** Where the "you have been told" mark for that line lives, per account, so one account does not silence another. */
export function queueNoticeKey(username: string): string {
  return `kokogram.queue-notice:${username}`;
}

/** Said once per account, and only in the state it is about. */
export function queueNoticeWanted(sealed: boolean, alreadyTold: boolean): boolean {
  return !sealed && !alreadyTold;
}
