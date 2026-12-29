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
