// Two real clients and one real server process (the Bun server): register, publish keys, open a chat, send,
// receive, reply, edit, delete, read sync between a user's own devices, and delivery to a device that was offline.
// Needs `bun` on the PATH and the WASM build (npm run crypto).
import 'fake-indexeddb/auto';
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { initCrypto } from './e2e';
import { Engine, type EngineEvent } from './engine';
import { openStore, type OutRow } from './idb';
import { IMAGE_MAX_BYTES, IMAGE_TEXT } from './rules';
import { startServer, until, type TestServer } from './testserver';

let server: TestServer;
let url: string;
const engines: Engine[] = [];

let dbCount = 0;
async function client(name: string, register: boolean): Promise<Engine> {
  const e = new Engine(url, 'test-' + dbCount, openStore('e2e-' + dbCount++));
  engines.push(e);
  await e.signIn(name, 'correct horse battery', register);
  await until('socket', () => e.online);
  return e;
}

const texts = async (e: Engine, chat: number) => (await e.history(chat, null, 50)).map((m) => (m.deleted ? '(deleted)' : m.content));

beforeAll(async () => {
  await initCrypto(readFileSync(new URL('./wasm/kokogram_crypto_bg.wasm', import.meta.url)));
  server = await startServer(0);
  url = server.url;
}, 30000);

afterAll(() => {
  for (const e of engines) e.stop();
  server?.stop();
});

describe('encrypted conversation across devices', () => {
  it('sends, receives, replies, edits, deletes and syncs reads', async () => {
    const alice = await client('alice', true);
    const bob = await client('bob', true);
    const events: EngineEvent[] = [];
    bob.on((e) => events.push(e));

    const chat = await alice.openChat('bob');
    await bob.refreshState();
    expect(bob.state!.chats.some((c) => c.id === chat && c.peer === 'alice')).toBe(true);

    await alice.send(chat, 'hello bob');
    await until('bob receives', async () => (await texts(bob, chat)).includes('hello bob'));
    await until('alice keeps her copy', async () => (await texts(alice, chat)).includes('hello bob'));
    expect(events.some((e) => e.t === 'notify')).toBe(true);
    expect(await bob.unread(chat)).toBe(1);

    const first = (await bob.history(chat, null, 10))[0]!;
    await bob.send(chat, 'hi alice', first.id);
    await until('alice receives the reply', async () => (await texts(alice, chat)).includes('hi alice'));
    const reply = (await alice.history(chat, null, 10)).find((m) => m.content === 'hi alice')!;
    const mine = (await alice.history(chat, null, 10)).find((m) => m.content === 'hello bob')!;
    expect(reply.reply_to).toBe(mine.id);

    await alice.edit(mine.id, 'hello bob (edited)');
    await until('bob sees the edit', async () => (await texts(bob, chat)).includes('hello bob (edited)'));
    await alice.delete(mine.id);
    await until('bob sees the delete', async () => (await texts(bob, chat)).includes('(deleted)'));

    // Marking read on one device moves the marker on the user's other device.
    const bob2 = await client('bob', false);
    await bob.send(chat, 'to both of my devices');
    await until('own other device gets the copy', async () => (await texts(bob2, chat)).includes('to both of my devices'));
    await alice.send(chat, 'unread one');
    await until('bob2 receives', async () => (await texts(bob2, chat)).includes('unread one'));
    await until('bob receives', async () => (await texts(bob, chat)).includes('unread one'));
    expect(await bob2.unread(chat)).toBe(1);
    await bob.markRead(chat);
    await until('read sync', async () => (await bob2.unread(chat)) === 0);

    // The safety number is the same on both sides.
    const a = await alice.safetyNumbers('bob');
    const b = await bob.safetyNumbers('alice');
    expect(a.length).toBeGreaterThan(0);
    expect(a[0]!.number).toBe(b[0]!.number);

    // Muting a chat silences it. The alert is the sound, so the decision is made where the alert is raised - the same
    // place the core makes it (core.rs, chat_muted) - and the count stays.
    const alerts = () => events.filter((e) => e.t === 'notify').length;
    const beforeMute = alerts();
    await bob.api.chatSettings(chat, { muted: true });
    await bob.refreshState();
    await alice.send(chat, 'while muted');
    await until('bob receives the muted one', async () => (await texts(bob, chat)).includes('while muted'));
    await new Promise((r) => setTimeout(r, 300));
    expect(alerts()).toBe(beforeMute);
    expect(await bob.unread(chat)).toBe(1);
    await bob.api.chatSettings(chat, { muted: false });
    await bob.refreshState();
    await alice.send(chat, 'after unmute');
    await until('the alert comes back once the chat is unmuted', async () => alerts() === beforeMute + 1);

    // A key change: bob's device has no session left (a reinstall), and alice's pin for it is not the key he sends
    // with. What he sends now is held rather than dropped - it is the message most likely to be real and least likely to
    // be trusted - and it opens once alice accepts the new number.
    for (const p of await bob.db.pinsOf('alice')) await bob.db.sessionDrop('alice', p.device);
    for (const p of await alice.db.pinsOf('bob')) await alice.db.keep.pinPut('bob', p.device, 'not-the-key-he-uses');
    const aliceEvents: EngineEvent[] = [];
    alice.on((e) => aliceEvents.push(e));
    await bob.send(chat, 'after the change');
    await until('alice is told the key changed', async () => aliceEvents.some((e) => e.t === 'key-changed'), 20000);
    expect(await texts(alice, chat)).not.toContain('after the change');
    await alice.acceptKeyChange('bob');
    await until('the held message opens once the change is accepted', async () => (await texts(alice, chat)).includes('after the change'), 20000);
  }, 60000);

  it('delivers to a device that was offline', async () => {
    const carol = await client('carol', true);
    const dave = await client('dave', true);
    const chat = await carol.openChat('dave');
    await dave.refreshState();
    await carol.send(chat, 'first');
    await until('dave gets first', async () => (await texts(dave, chat)).includes('first'));
    dave.stop();
    await carol.send(chat, 'while you were away');
    await until('carol keeps her copy', async () => (await texts(carol, chat)).includes('while you were away'));
    await dave.restore();
    await until('dave catches up', async () => (await texts(dave, chat)).includes('while you were away'));
  }, 60000);

  it('sends a profile picture to the people you chat with, and takes it back', async () => {
    const hal = await client('alice', false);
    const ivy = await client('bob', false);
    await hal.openChat('bob');
    await ivy.refreshState();
    const pic = { mime: 'image/webp', data: Buffer.from(new Uint8Array(3000).map((_, i) => i * 7)).toString('base64'), w: 128, h: 128 };
    await hal.setAvatar(pic);
    expect((await hal.avatars()).alice).toEqual(pic);
    await until('ivy gets it', async () => (await ivy.avatars()).alice !== undefined);
    expect((await ivy.avatars()).alice).toEqual(pic);
    // A device that signs in after the picture went out still gets it, with the first message it receives.
    const ivy2 = await client('bob', false);
    await ivy2.refreshState();
    expect((await ivy2.avatars()).alice).toBeUndefined();
    await hal.send(await hal.openChat('bob'), 'hello new device');
    await until('the new device gets the picture', async () => (await ivy2.avatars()).alice !== undefined);
    expect((await ivy2.avatars()).alice).toEqual(pic);
    ivy2.stop();
    // Nobody can set a picture for someone else: ivy's own entry stays empty.
    expect((await ivy.avatars()).bob).toBeUndefined();
    await expect(hal.setAvatar({ ...pic, w: 129 })).rejects.toThrow(/usable/);
    const fails: string[] = [];
    hal.on((e) => e.t === 'send-failed' && fails.push(e.message));
    await hal.setAvatar(null);
    await until('ivy sees it removed', async () => fails.length > 0 || (await ivy.avatars()).alice === undefined);
    expect(fails).toEqual([]);
    // The picture is not a message: no chat shows it.
    expect((await ivy.history(await ivy.openChat('alice'), null, 50)).some((m) => m.content.includes('avatar'))).toBe(false);
    // A display name travels the same way, and clears the same way.
    await hal.setName('  Alice From Agadir  ');
    expect((await hal.names()).alice).toBe('Alice From Agadir');
    await until('ivy gets the name', async () => (await ivy.names()).alice === 'Alice From Agadir');
    expect((await ivy.names()).bob).toBeUndefined();
    await expect(hal.setName('x'.repeat(33))).rejects.toThrow(/32 characters/);
    await expect(hal.setName('two\nlines')).rejects.toThrow(/control characters/);
    // A device that signs in after the name went out still gets it: either with the next message, or earlier if the other
    // side syncs its name again in the meantime. Which of those happens first is a race, and the client is right in both
    // cases - a name that is known is shown - so this asserts the settled state and not the order. It used to assert the
    // new device had no name yet, and that failed in CI while passing here, which is what a test of the order looks like.
    const ivy3 = await client('bob', false);
    await ivy3.refreshState();
    await hal.send(await hal.openChat('bob'), 'hello once more');
    await until('the new device gets the name', async () => (await ivy3.names()).alice === 'Alice From Agadir');
    ivy3.stop();
    const nameFails: string[] = [];
    hal.on((e) => e.t === 'send-failed' && nameFails.push(e.message));
    await hal.setName(null);
    await until('ivy sees the name cleared', async () => nameFails.length > 0 || (await ivy.names()).alice === undefined);
    expect(nameFails).toEqual([]);
  }, 60000);

  it('sends a picture at the size limit through the real server, and refuses bad ones', async () => {
    // Registration is limited to 5 per hour per address, so this reuses carol and dave on fresh devices.
    const fay = await client('carol', false);
    const gus = await client('dave', false);
    const chat = await fay.openChat('dave');
    await gus.refreshState();
    // Not a decodable picture, only bytes: the engine and the server care about size and shape, the browser draws it.
    const bytes = new Uint8Array(IMAGE_MAX_BYTES);
    for (let i = 0; i < bytes.length; i++) bytes[i] = (i * 2654435761) >>> 24;
    const big = { mime: 'image/png', data: Buffer.from(bytes).toString('base64'), w: 640, h: 480 };
    const failures: string[] = [];
    fay.on((e) => e.t === 'send-failed' && failures.push(e.message));
    await fay.send(chat, 'look at this', null, big);
    await fay.send(chat, '', null, { ...big, data: 'AAAA', w: 1, h: 1 });
    await until('gus gets both', async () => failures.length > 0 || (await gus.history(chat, null, 10)).length === 2);
    expect(failures).toEqual([]);
    const [first, second] = await gus.history(chat, null, 10);
    expect(first!.content).toBe('look at this');
    expect(first!.image).toEqual(big);
    expect(second!.content).toBe(IMAGE_TEXT);
    expect(second!.image!.w).toBe(1);
    await until('fay keeps hers', async () => (await fay.history(chat, null, 10)).every((m) => m.image !== undefined) && (await fay.history(chat, null, 10)).length === 2);
    await expect(fay.send(chat, 'x', null, { ...big, data: Buffer.from(new Uint8Array(IMAGE_MAX_BYTES + 100)).toString('base64') })).rejects.toThrow(/too large/);
    await expect(fay.send(chat, 'x', null, { ...big, mime: 'image/svg+xml' })).rejects.toThrow(/supported/);
    await expect(fay.send(chat, 'x', null, { ...big, data: 'not base64!' })).rejects.toThrow(/supported/);
  }, 60000);

  it('refuses an empty or oversized message', async () => {
    const erin = await client('erin', true);
    const chat = await erin.openChat('erin');
    await expect(erin.send(chat, '   ')).rejects.toThrow(/empty/);
    await expect(erin.send(chat, 'x'.repeat(4001))).rejects.toThrow(/longer/);
  }, 30000);

  it('runs a group: one sender key, a second device, an edit, and a removed member loses what follows', async () => {
    // Registration is rate limited per address, so earlier users sign in on fresh devices, and the heavy picture senders are avoided: the server limits bytes per user.
    const erin = await client('erin', false);
    const carol = await client('carol', false);
    const dave = await client('dave', false);
    const group = await erin.createGroup('crew', ['carol', 'dave']);
    await until('members see the group', async () => {
      await carol.refreshState();
      await dave.refreshState();
      return [carol, dave].every((e) => e.state!.chats.some((c) => c.id === group && c.kind === 'group' && c.peer === 'crew' && c.members?.length === 3));
    });

    await erin.send(group, 'welcome all');
    await until('carol and dave read it', async () => (await texts(carol, group)).includes('welcome all') && (await texts(dave, group)).includes('welcome all'));

    const carol2 = await client('carol', false);
    await until('the new device sees the group', async () => carol2.state!.chats.some((c) => c.id === group));
    await carol.send(group, 'thanks');
    await until('everyone reads carol', async () => (await texts(erin, group)).includes('thanks') && (await texts(dave, group)).includes('thanks') && (await texts(carol2, group)).includes('thanks'));

    const mine = (await erin.history(group, null, 50)).find((m) => m.content === 'welcome all')!;
    await erin.edit(mine.id, 'welcome, everyone');
    await until('the edit arrives', async () => (await texts(carol, group)).includes('welcome, everyone'));

    await erin.removeGroupMember(group, 'dave');
    await erin.send(group, 'just us now');
    await until('carol gets it', async () => (await texts(carol, group)).includes('just us now') && (await texts(carol2, group)).includes('just us now'));
    await new Promise((r) => setTimeout(r, 500));
    expect(await texts(dave, group)).not.toContain('just us now');
    await expect(carol.removeGroupMember(group, 'erin')).rejects.toThrow();
    for (const e of [erin, carol, dave, carol2]) e.stop();
  }, 60000);
});

describe('the sealed queue is written once', () => {
  // The queue is sealed when a row is written and never re-sealed by a later pass. That is not a nicety: a pass that
  // re-seals gives the same words a fresh nonce, which the store sees as a different row, and a flush that is asked for
  // another pass each time never settles. It looked like a crash in the worker when it was first wired in; it was this.
  it('writes a queued row once, and leaves its sealed body untouched on the next pass', async () => {
    const store = openStore('e2e-count');
    const writes: { id: string; content: string; payload: string; prepared: OutRow['prepared'] }[] = [];
    const counting = {
      ...store,
      outboxPut: (row: OutRow) => {
        writes.push({ id: row.client_id, content: row.content, payload: row.payload, prepared: row.prepared });
        return store.outboxPut(row);
      },
    } as typeof store;

    const e = new Engine(url, 'test-count', counting);
    engines.push(e);
    await e.signIn('counter', 'correct horse battery', true);
    await until('socket', () => e.online);
    const other = await client('counted', true);
    const chat = await e.openChat(other.username!);
    await other.refreshState();

    const id = await e.send(chat, 'one row, written once');
    await until('sent', async () => (await texts(e, chat)).includes('one row, written once'));
    const mine = writes.filter((w) => w.id === id);
    // The row as it is queued, once more to say the flush is about to try it, and once more to record the envelopes it is
    // waiting to send. Never a fourth write, and never a different body: the middle write carries the same sealed strings
    // through, which is what keeps a state written before the attempt from re-sealing the words.
    expect(mine).toHaveLength(3);
    expect(mine[0]!.prepared).toBeNull();
    expect(mine[1]!.prepared).toBeNull();
    expect(mine[2]!.prepared).toHaveLength(1);
    expect(mine[1]!.content).toBe(mine[0]!.content);
    expect(mine[2]!.content).toBe(mine[0]!.content);
    expect(mine[2]!.payload).toBe(mine[0]!.payload);
    expect(mine[0]!.content.startsWith('enc:v1:')).toBe(true);

    // Another pass over an empty queue writes nothing at all.
    const before = writes.length;
    await e.flush();
    expect(writes.length).toBe(before);

    // And the two encryptions of the same words can never be mistaken for each other: the row is sealed with the device
    // key, the envelope is encrypted with the session, and a later edit that prepared the envelope from the sealed field
    // would put a body on the wire that the other side cannot open. This says they are not the same string.
    const envelope = mine[2]!.prepared![0]!.body;
    expect(envelope.startsWith('enc:v1:')).toBe(false);
    expect(envelope).not.toBe(mine[0]!.payload);
    expect(envelope).not.toContain('one row, written once');
  }, 30000);
});
