import type { AppState, Message, ServerIcon } from './protocol';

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

export interface MemberInfo {
  username: string;
  role: 'owner' | 'admin' | 'member';
  /** ms epoch. For memberships older than the server upgrade this is the account creation time. */
  joined: number;
  account_created: number;
  messages: number;
  online: boolean;
}

export class Api {
  constructor(public base: string, public token: string | null = null) {}

  private async call<T>(method: string, path: string, body?: unknown): Promise<T> {
    const headers: Record<string, string> = {};
    if (body !== undefined) headers['content-type'] = 'application/json';
    if (this.token) headers.authorization = 'Bearer ' + this.token;
    let res: Response;
    try {
      res = await fetch(this.base + path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
    } catch {
      throw new ApiError(0, "Can't reach the server.");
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

  register = (username: string, password: string) => this.call<{ token: string; username: string }>('POST', '/api/register', { username, password });
  login = (username: string, password: string) => this.call<{ token: string; username: string }>('POST', '/api/login', { username, password });
  logout = () => this.call<unknown>('POST', '/api/logout');
  state = () => this.call<AppState>('GET', '/api/state');
  history = (channel: number, before?: number, limit = 50) =>
    this.call<Message[]>('GET', `/api/channels/${channel}/messages?limit=${limit}${before ? '&before=' + before : ''}`);
  createServer = (name: string) => this.call<{ server_id: number }>('POST', '/api/servers', { name });
  createChannel = (server: number, name: string) => this.call<{ channel_id: number }>('POST', `/api/servers/${server}/channels`, { name });
  invite = (server: number) => this.call<{ code: string }>('POST', `/api/servers/${server}/invites`);
  join = (code: string) => this.call<{ server_id: number }>('POST', '/api/join', { code });
  appearanceGet = () => this.call<{ appearance: { theme: string; shape: string; accent: string } | null }>('GET', '/api/appearance');
  appearancePut = (a: { theme: string; shape: string; accent: string }) => this.call<unknown>('PUT', '/api/appearance', a);
  pushKey = () => this.call<{ key: string }>('GET', '/api/push/key');
  pushAdd = (b: { kind: string; endpoint: string; p256dh?: string; auth?: string }) => this.call<unknown>('POST', '/api/push', b);
  pushRemove = (endpoint: string) => this.call<unknown>('POST', '/api/push/remove', { endpoint });
  memberInfo = (server: number, name: string) =>
    this.call<MemberInfo>('GET', `/api/servers/${server}/members/${encodeURIComponent(name)}`);
  openDm = (username: string) => this.call<{ channel_id: number }>('POST', '/api/dms', { username });
  createCategory = (server: number, name: string) => this.call<{ category_id: number }>('POST', `/api/servers/${server}/categories`, { name });
  renameCategory = (id: number, name: string) => this.call<unknown>('POST', `/api/categories/${id}/rename`, { name });
  deleteCategory = (id: number) => this.call<unknown>('POST', `/api/categories/${id}/delete`);
  setChannelCategory = (channel: number, category: number | null) => this.call<unknown>('POST', `/api/channels/${channel}/category`, { category });
  searchUsers = (q: string) => this.call<string[]>('GET', `/api/users?q=${encodeURIComponent(q)}`);
  serverSettings = (server: number, b: { name?: string; icon?: ServerIcon | null }) => this.call<unknown>('POST', `/api/servers/${server}/settings`, b);
  renameChannel = (id: number, name: string) => this.call<unknown>('POST', `/api/channels/${id}/rename`, { name });
  deleteChannel = (id: number) => this.call<unknown>('POST', `/api/channels/${id}/delete`);
  leaveServer = (server: number) => this.call<unknown>('POST', `/api/servers/${server}/leave`);
  deleteServer = (server: number, name: string) => this.call<unknown>('POST', `/api/servers/${server}/delete`, { name });
  kick = (server: number, name: string) => this.call<unknown>('DELETE', `/api/servers/${server}/members/${encodeURIComponent(name)}`);
}
