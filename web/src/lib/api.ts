import type { AppState } from './protocol';

export class ApiError extends Error {
  constructor(public status: number, message: string) {
    super(message);
  }
}

/** Where the chat server lives: runtime override first, then the build-time default, then this origin. */
export function serverBase(override: string | null, buildTime: string, origin: string): string {
  for (const c of [override, buildTime]) {
    if (!c) continue;
    try {
      const u = new URL(c);
      if (u.protocol === 'https:' || u.protocol === 'http:') return u.origin;
    } catch {
      /* fall through */
    }
  }
  return origin;
}

export const wsUrl = (base: string) => base.replace(/^http/, 'ws') + '/ws';

export interface DeviceKey {
  device_id: number;
  device: string;
  identity_key: string;
  signing_key: string;
}

export interface Bundle {
  device_id: number;
  device: string;
  identity_key: string;
  signing_key: string;
  signed_prekey: { id: number; key: string; signature: string };
  one_time_prekey: { id: number; key: string } | null;
}

export interface DeviceInfo {
  id: number;
  name: string;
  created: number;
  last_active: number;
  current: boolean;
}

/**
 * How long one request may stay unanswered. Measured before this existed: with `/api/state` held open and never answered,
 * the page showed the cached chat list for 45 s and said nothing at all - no error, no spinner, no line - so a stalled
 * fetch and a working app looked the same. A bound turns a hang into a failure the caller can report; what the state
 * fetch then says is the store's line, which names the request rather than the server.
 */
export const REQUEST_LIMIT_MS = 30_000;

export class Api {
  constructor(public base: string, public token: string | null = null) {}

  private async call<T>(method: string, path: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers['content-type'] = 'application/json';
    if (this.token) headers.authorization = 'Bearer ' + this.token;
    let res: Response;
    // A request that hangs is not a request that finishes late: without this the promise can stand for ever and the app
    // keeps showing whatever it had cached, with nothing on screen saying the answer never came.
    const ctl = new AbortController();
    const timer = setTimeout(() => ctl.abort(), REQUEST_LIMIT_MS);
    try {
      res = await fetch(this.base + path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body), signal: ctl.signal });
    } catch {
      throw new ApiError(0, "Can't reach the server.");
    } finally {
      clearTimeout(timer);
    }
    const text = await res.text();
    let json: unknown = null;
    try {
      json = text ? JSON.parse(text) : null;
    } catch {
      /* not JSON */
    }
    if (!res.ok) {
      const msg = json && typeof json === 'object' && 'error' in json && typeof (json as { error: unknown }).error === 'string' ? (json as { error: string }).error : 'Request failed.';
      throw new ApiError(res.status, msg);
    }
    return json as T;
  }

  register = (username: string, password: string, device: string, recovery: string) => this.call<{ token: string; username: string }>('POST', '/api/register', { username, password, device, recovery });
  recover = (username: string, recovery: string, password: string, device: string) => this.call<{ token: string; username: string }>('POST', '/api/recover', { username, recovery, password, device });
  recoveryIsSet = async () => (await this.call<{ set: boolean }>('GET', '/api/account/recovery')).set;
  recoveryPut = (password: string, recovery: string) => this.call<unknown>('PUT', '/api/account/recovery', { password, recovery });
  login = (username: string, password: string, device: string) => this.call<{ token: string; username: string }>('POST', '/api/login', { username, password, device });
  logout = () => this.call<unknown>('POST', '/api/logout');
  state = () => this.call<AppState>('GET', '/api/state');
  openChat = (username: string) => this.call<{ chat_id: number }>('POST', '/api/chats', { username });
  createGroup = (name: string, members: string[]) => this.call<{ chat_id: number }>('POST', '/api/groups', { name, members });
  addGroupMember = (chat: number, username: string) => this.call<unknown>('POST', `/api/groups/${chat}/members`, { username });
  removeGroupMember = (chat: number, username: string) => this.call<unknown>('DELETE', `/api/groups/${chat}/members/${encodeURIComponent(username)}`);
  chatSettings = (chat: number, b: { pinned?: boolean; muted?: boolean; archived?: boolean }) => this.call<unknown>('POST', `/api/chats/${chat}/settings`, b);
  searchUsers = (q: string) => this.call<string[]>('GET', `/api/users?q=${encodeURIComponent(q)}`);
  block = (name: string) => this.call<unknown>('POST', `/api/users/${encodeURIComponent(name)}/block`);
  unblock = (name: string) => this.call<unknown>('POST', `/api/users/${encodeURIComponent(name)}/unblock`);
  blocked = () => this.call<string[]>('GET', '/api/blocks');
  devices = () => this.call<DeviceInfo[]>('GET', '/api/devices');
  putBundle = (b: unknown) => this.call<unknown>('PUT', '/api/keys/bundle', b);
  addOtks = (one_time_prekeys: unknown) => this.call<unknown>('POST', '/api/keys/otks', { one_time_prekeys });
  keyCount = async () => (await this.call<{ count: number }>('GET', '/api/keys/count')).count;
  /** Who holds which identity, without claiming any one-time key. */
  deviceKeys = async (name: string) => (await this.call<{ devices: DeviceKey[] }>('GET', `/api/keys/${encodeURIComponent(name)}/devices`)).devices;
  /** One device's bundle. The server hands out one of its one-time keys with it, once. */
  bundle = async (name: string, device: number) => {
    const r = await this.call<{ devices: Bundle[] }>('GET', `/api/keys/${encodeURIComponent(name)}?device=${device}`);
    if (!r.devices[0]) throw new ApiError(404, 'That device has no keys.');
    return r.devices[0];
  };
  /** The three privacy settings, as the account has them. */
  settings = () => this.call<{ presence: boolean; read_receipts: boolean; typing: boolean }>('GET', '/api/settings');
  saveSettings = (b: { presence: boolean; read_receipts: boolean; typing: boolean }) => this.call<unknown>('PUT', '/api/settings', b);
  appearanceGet = () => this.call<{ appearance: { theme: string; shape: string; accent: string } | null }>('GET', '/api/appearance');
  appearancePut = (a: { theme: string; shape: string; accent: string }) => this.call<unknown>('PUT', '/api/appearance', a);
  pushAdd = (b: { kind: string; endpoint: string; p256dh?: string; auth?: string }) => this.call<unknown>('POST', '/api/push', b);
  pushKey = () => this.call<{ key: string }>('GET', '/api/push/vapid');
  pushRemove = (endpoint: string) => this.call<unknown>('POST', '/api/push/remove', { endpoint });
}
