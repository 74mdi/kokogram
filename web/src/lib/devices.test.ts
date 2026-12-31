import { describe, expect, it } from 'vitest';
import { QUEUE_SEAL_NOTICE, deviceNoticeWanted, deviceNoticeKey, otherDevices, queueNoticeKey, queueNoticeWanted, type Device } from './devices';

const device = (id: number, current: boolean, created: number): Device => ({ id, name: `d${id}`, created, last_active: created, current });

describe('the other devices on an account', () => {
  it('leaves this one out and puts the oldest first', () => {
    const list = [device(3, false, 300), device(1, true, 100), device(2, false, 200)];
    expect(otherDevices(list).map((d) => d.id)).toEqual([2, 3]);
  });
  it('is empty when this is the only device', () => {
    expect(otherDevices([device(1, true, 100)])).toEqual([]);
  });
});

describe('when the notice is worth showing', () => {
  it('shows once for an account that has another device', () => {
    expect(deviceNoticeWanted([device(2, false, 200)], false)).toBe(true);
    expect(deviceNoticeWanted([device(2, false, 200)], true)).toBe(false);
  });
  it('says nothing when there is no other device to lose messages on', () => {
    expect(deviceNoticeWanted([], false)).toBe(false);
  });
  it('keeps a separate mark per account, so one account cannot silence another', () => {
    expect(deviceNoticeKey('sam')).not.toBe(deviceNoticeKey('alex'));
    expect(deviceNoticeKey('sam')).toContain('sam');
  });
});

describe('the queue seal notice', () => {
  it('is said when the queue is not sealed, and only once', () => {
    expect(queueNoticeWanted(false, false)).toBe(true);
    expect(queueNoticeWanted(false, true)).toBe(false);
  });

  it('says nothing when the queue is sealed: silence is the signal', () => {
    expect(queueNoticeWanted(true, false)).toBe(false);
    expect(queueNoticeWanted(true, true)).toBe(false);
  });

  it('is marked per account, so one account cannot silence another', () => {
    expect(queueNoticeKey('alice')).not.toBe(queueNoticeKey('bob'));
  });

  it('says what is true in that state and what clears it, and never tells the person to update', () => {
    expect(QUEUE_SEAL_NOTICE).toContain('could not seal the messages this device has not sent yet');
    expect(QUEUE_SEAL_NOTICE).toContain('opening the app again clears this');
    expect(QUEUE_SEAL_NOTICE.toLowerCase()).not.toContain('update');
    expect(QUEUE_SEAL_NOTICE.toLowerCase()).not.toContain('newer');
  });
});
