import { Api } from './api';
import { store } from './store.svelte';

export async function createServer(name: string): Promise<void> {
  const api = new Api(store.base, store.token);
  try {
    await api.createServer(name);
    await store.refresh();
  } catch (e) {
    store.error = e instanceof Error ? e.message : '';
  }
}

/** Slash commands typed in the composer. Returns a short result line, or null when the text is not a command. */
export async function slashCommand(text: string, serverId: number | null, serverName: string): Promise<string | null> {
  if (!text.startsWith('/')) return null;
  const [cmd, ...rest] = text.trim().split(/\s+/);
  const arg = (rest[0] ?? '').replace(/^@/, '');
  const api = new Api(store.base, store.token);
  try {
    if (serverId === null) return 'Slash commands work inside a server.';
    if (cmd === '/kick') {
      if (!arg) return 'Usage: /kick username';
      await api.kick(serverId, arg);
      await store.refresh();
      return `Removed ${arg} from ${serverName}.`;
    }
    if (cmd === '/invite') {
      const { code } = await api.invite(serverId);
      if (!arg) return `Invite code for ${serverName}: ${code}`;
      const { channel_id } = await api.openDm(arg);
      await store.refresh();
      store.send(channel_id, `Join ${serverName} with invite code ${code}`);
      return `Sent an invite to ${arg}.`;
    }
    return `Unknown command ${cmd}. Try /kick or /invite.`;
  } catch (e) {
    return e instanceof Error ? e.message : 'Command failed.';
  }
}
