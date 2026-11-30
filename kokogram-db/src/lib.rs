//! SQLite storage (WAL, one file). All access goes through one connection behind a mutex:
//! queries are tiny and this keeps memory flat on a 512 MB box.
use argon2::password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use kokogram_core::{normalize_username, password_ok, MESSAGE_MAX_BYTES};
use kokogram_protocol::{CategoryInfo, ChannelInfo, Message, Role, ServerIcon, ServerInfo, State};
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::sync::Mutex;

#[derive(Debug, PartialEq, Eq)]
pub enum DbError {
    Invalid(String),
    Conflict(String),
    NotFound,
    Forbidden,
    Auth,
    Internal(String),
}

impl From<rusqlite::Error> for DbError {
    fn from(e: rusqlite::Error) -> Self {
        DbError::Internal(e.to_string())
    }
}

type R<T> = Result<T, DbError>;

pub const RESUME_LIMIT: usize = 500;
pub const MAX_NAME: usize = 48;
pub const MAX_PUSH_PER_USER: usize = 10;

#[derive(Debug, Clone, PartialEq)]
pub struct PushSub {
    pub user_id: i64,
    pub kind: String,
    pub endpoint: String,
    pub p256dh: Option<String>,
    pub auth: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemberInfo {
    pub user_id: i64,
    pub username: String,
    pub role: Role,
    pub account_created: i64,
    pub joined: i64,
    pub messages: i64,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE, pass TEXT NOT NULL, created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), created INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS servers(id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS members(server_id INTEGER NOT NULL REFERENCES servers(id), user_id INTEGER NOT NULL REFERENCES users(id), role INTEGER NOT NULL, PRIMARY KEY(server_id,user_id));
CREATE TABLE IF NOT EXISTS channels(id INTEGER PRIMARY KEY, server_id INTEGER REFERENCES servers(id), name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS categories(id INTEGER PRIMARY KEY, server_id INTEGER NOT NULL REFERENCES servers(id), name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS dm_members(channel_id INTEGER NOT NULL REFERENCES channels(id), user_id INTEGER NOT NULL REFERENCES users(id), PRIMARY KEY(channel_id,user_id));
CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY AUTOINCREMENT, channel_id INTEGER NOT NULL REFERENCES channels(id), author_id INTEGER NOT NULL REFERENCES users(id), client_id TEXT NOT NULL, content TEXT NOT NULL, reply_to INTEGER, created INTEGER NOT NULL, edited INTEGER, deleted INTEGER NOT NULL DEFAULT 0, UNIQUE(author_id,client_id));
CREATE INDEX IF NOT EXISTS msg_chan ON messages(channel_id,id);
CREATE TABLE IF NOT EXISTS invites(code TEXT PRIMARY KEY, server_id INTEGER NOT NULL REFERENCES servers(id), created_by INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS push_subs(id INTEGER PRIMARY KEY, user_id INTEGER NOT NULL REFERENCES users(id), kind TEXT NOT NULL, endpoint TEXT NOT NULL UNIQUE, p256dh TEXT, auth TEXT, created INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS push_user ON push_subs(user_id);
CREATE TABLE IF NOT EXISTS push_vapid(id INTEGER PRIMARY KEY CHECK(id=1), priv BLOB NOT NULL, pub TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS appearance(user_id INTEGER PRIMARY KEY REFERENCES users(id), theme TEXT NOT NULL, shape TEXT NOT NULL, accent TEXT NOT NULL, updated INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS webhooks(id INTEGER PRIMARY KEY, channel_id INTEGER NOT NULL REFERENCES channels(id), user_id INTEGER NOT NULL REFERENCES users(id), token_hash TEXT NOT NULL, created_by INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS reads(user_id INTEGER NOT NULL, channel_id INTEGER NOT NULL, last_id INTEGER NOT NULL, PRIMARY KEY(user_id,channel_id));
";

#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    pub theme: String,
    pub shape: String,
    pub accent: String,
    pub updated: i64,
}

pub struct Db {
    c: Mutex<Connection>,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn role_i(r: &Role) -> i64 {
    match r {
        Role::Owner => 0,
        Role::Admin => 1,
        Role::Member => 2,
    }
}
fn role_from(i: i64) -> Role {
    match i {
        0 => Role::Owner,
        1 => Role::Admin,
        _ => Role::Member,
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hash_token(t: &str) -> String {
    hex(&Sha256::digest(t.as_bytes()))
}

fn clean_name(n: &str) -> R<String> {
    let n = n.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME || n.chars().any(|c| c.is_control()) {
        return Err(DbError::Invalid(format!("name must be 1 to {MAX_NAME} characters")));
    }
    Ok(n.to_string())
}

const MSG_COLS: &str = "m.id,m.channel_id,u.username,m.client_id,m.content,m.reply_to,m.created,m.edited,m.deleted";

fn row_msg(r: &rusqlite::Row) -> rusqlite::Result<Message> {
    let deleted: i64 = r.get(8)?;
    let content: String = r.get(4)?;
    Ok(Message {
        id: r.get(0)?,
        channel_id: r.get(1)?,
        author: r.get(2)?,
        client_id: r.get(3)?,
        content: if deleted != 0 { String::new() } else { content },
        reply_to: r.get(5)?,
        created: r.get(6)?,
        edited: r.get(7)?,
        deleted: deleted != 0,
    })
}

impl Db {
    pub fn open(path: &str) -> R<Db> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        c.pragma_update(None, "foreign_keys", "ON")?;
        c.pragma_update(None, "cache_size", -2000)?;
        c.execute_batch(SCHEMA)?;
        // Added later: when a user joined a server. Older rows stay NULL and read back as the account creation time.
        let has: bool = c.prepare("SELECT 1 FROM pragma_table_info('members') WHERE name='joined'")?.exists([])?;
        if !has {
            c.execute_batch("ALTER TABLE members ADD COLUMN joined INTEGER")?;
        }
        for col in ["icon_letter", "icon_font", "icon_fg", "icon_bg"] {
            let has: bool = c.prepare("SELECT 1 FROM pragma_table_info('servers') WHERE name=?")?.exists([col])?;
            if !has {
                c.execute_batch(&format!("ALTER TABLE servers ADD COLUMN {col} TEXT"))?;
            }
        }
        let has: bool = c.prepare("SELECT 1 FROM pragma_table_info('channels') WHERE name='category_id'")?.exists([])?;
        if !has {
            c.execute_batch("ALTER TABLE channels ADD COLUMN category_id INTEGER")?;
        }
        Ok(Db { c: Mutex::new(c) })
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.c.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---- accounts ----
    pub fn register(&self, username: &str, password: &str) -> R<()> {
        let name = normalize_username(username).map_err(|e| DbError::Invalid(format!("username: {e:?}")))?;
        if !password_ok(password) {
            return Err(DbError::Invalid("password must be 8 to 128 bytes".into()));
        }
        let salt = SaltString::generate(&mut OsRng);
        let hash = Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|e| DbError::Internal(e.to_string()))?.to_string();
        let c = self.c();
        match c.execute("INSERT INTO users(username,pass,created) VALUES(?,?,?)", params![name, hash, now()]) {
            Ok(_) => Ok(()),
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => Err(DbError::Conflict("username taken".into())),
            Err(e) => Err(e.into()),
        }
    }

    pub fn login(&self, username: &str, password: &str) -> R<String> {
        let name = username.to_lowercase();
        let row: Option<(i64, String)> = self.c().query_row("SELECT id,pass FROM users WHERE username=?", [&name], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        // Always burn a hash so unknown users and wrong passwords cost the same.
        let (uid, stored) = match row {
            Some(x) => x,
            None => {
                let salt = SaltString::generate(&mut OsRng);
                let _ = Argon2::default().hash_password(password.as_bytes(), &salt);
                return Err(DbError::Auth);
            }
        };
        // Webhook bot accounts store a marker that is not a hash, so nobody can sign in as them.
        let parsed = PasswordHash::new(&stored).map_err(|_| DbError::Auth)?;
        Argon2::default().verify_password(password.as_bytes(), &parsed).map_err(|_| DbError::Auth)?;
        let mut raw = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut raw);
        let token = hex(&raw);
        self.c().execute("INSERT INTO sessions(token_hash,user_id,created) VALUES(?,?,?)", params![hash_token(&token), uid, now()])?;
        Ok(token)
    }

    pub fn user_for_token(&self, token: &str) -> Option<(i64, String)> {
        self.c().query_row("SELECT u.id,u.username FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=?", [hash_token(token)], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten()
    }

    pub fn revoke(&self, token: &str) -> R<()> {
        self.c().execute("DELETE FROM sessions WHERE token_hash=?", [hash_token(token)])?;
        Ok(())
    }

    // ---- appearance (synced per account; colors and shapes only, never message content) ----
    /// Saves the account's appearance. Last write wins. `accent` is "" (theme default) or "#rrggbb".
    pub fn set_appearance(&self, uid: i64, theme: &str, shape: &str, accent: &str) -> R<Appearance> {
        if !["system", "light", "dark", "amoled", "contrast"].contains(&theme) {
            return Err(DbError::Invalid("unknown theme".into()));
        }
        if !["rounded", "sharp", "pill"].contains(&shape) {
            return Err(DbError::Invalid("unknown shape".into()));
        }
        let hex_ok = accent.is_empty() || (accent.len() == 7 && accent.starts_with('#') && accent[1..].bytes().all(|b| b.is_ascii_hexdigit()));
        if !hex_ok {
            return Err(DbError::Invalid("accent must be empty or #rrggbb".into()));
        }
        let accent = accent.to_ascii_lowercase();
        let updated = now();
        self.c().execute(
            "INSERT INTO appearance(user_id,theme,shape,accent,updated) VALUES(?,?,?,?,?) ON CONFLICT(user_id) DO UPDATE SET theme=excluded.theme, shape=excluded.shape, accent=excluded.accent, updated=excluded.updated",
            params![uid, theme, shape, accent, updated],
        )?;
        Ok(Appearance { theme: theme.into(), shape: shape.into(), accent, updated })
    }

    pub fn appearance(&self, uid: i64) -> R<Option<Appearance>> {
        let c = self.c();
        let mut st = c.prepare("SELECT theme,shape,accent,updated FROM appearance WHERE user_id=?")?;
        let mut rows = st.query(params![uid])?;
        Ok(match rows.next()? {
            Some(r) => Some(Appearance { theme: r.get(0)?, shape: r.get(1)?, accent: r.get(2)?, updated: r.get(3)? }),
            None => None,
        })
    }

    // ---- push subscriptions ----
    /// Stores a push endpoint for the user. `kind` is "unifiedpush" or "webpush"; Web Push needs both keys.
    /// Re-registering the same endpoint moves it to this user and refreshes its keys.
    pub fn add_push(&self, uid: i64, kind: &str, endpoint: &str, p256dh: Option<&str>, auth: Option<&str>) -> R<()> {
        if kind != "unifiedpush" && kind != "webpush" {
            return Err(DbError::Invalid("kind must be unifiedpush or webpush".into()));
        }
        if endpoint.len() > 2048 || !endpoint.starts_with("https://") && !endpoint.starts_with("http://") {
            return Err(DbError::Invalid("endpoint must be an http or https URL under 2048 bytes".into()));
        }
        if kind == "webpush" && (p256dh.map_or(true, |k| k.is_empty() || k.len() > 256) || auth.map_or(true, |k| k.is_empty() || k.len() > 128)) {
            return Err(DbError::Invalid("webpush needs p256dh and auth".into()));
        }
        let c = self.c();
        let n: i64 = c.query_row("SELECT COUNT(*) FROM push_subs WHERE user_id=? AND endpoint<>?", params![uid, endpoint], |r| r.get(0))?;
        if n >= MAX_PUSH_PER_USER as i64 {
            return Err(DbError::Conflict("too many push endpoints".into()));
        }
        c.execute(
            "INSERT INTO push_subs(user_id,kind,endpoint,p256dh,auth,created) VALUES(?,?,?,?,?,?) ON CONFLICT(endpoint) DO UPDATE SET user_id=excluded.user_id, kind=excluded.kind, p256dh=excluded.p256dh, auth=excluded.auth",
            params![uid, kind, endpoint, p256dh, auth, now()],
        )?;
        Ok(())
    }

    pub fn remove_push(&self, uid: i64, endpoint: &str) -> R<()> {
        self.c().execute("DELETE FROM push_subs WHERE user_id=? AND endpoint=?", params![uid, endpoint])?;
        Ok(())
    }

    /// Endpoints to notify for these users. The sender drops dead ones with `forget_push`.
    pub fn push_targets(&self, uids: &[i64]) -> R<Vec<PushSub>> {
        let c = self.c();
        let mut s = c.prepare("SELECT user_id,kind,endpoint,p256dh,auth FROM push_subs WHERE user_id=?")?;
        let mut out = vec![];
        for u in uids {
            for r in s.query_map([u], |r| Ok(PushSub { user_id: r.get(0)?, kind: r.get(1)?, endpoint: r.get(2)?, p256dh: r.get(3)?, auth: r.get(4)? }))? {
                out.push(r?);
            }
        }
        Ok(out)
    }

    /// Removes an endpoint the push service reported as gone (HTTP 404 or 410).
    pub fn forget_push(&self, endpoint: &str) -> R<()> {
        self.c().execute("DELETE FROM push_subs WHERE endpoint=?", [endpoint])?;
        Ok(())
    }

    /// The Web Push VAPID keypair, if one was generated yet. `priv` is the 32-byte P-256 scalar, `pub` the base64url uncompressed point.
    pub fn vapid(&self) -> R<Option<(Vec<u8>, String)>> {
        Ok(self.c().query_row("SELECT priv,pub FROM push_vapid WHERE id=1", [], |r| Ok((r.get(0)?, r.get(1)?))).optional()?)
    }

    /// Stores the VAPID keypair. The first write wins; callers re-read after a lost race.
    pub fn set_vapid(&self, priv_bytes: &[u8], pub_b64: &str) -> R<()> {
        self.c().execute("INSERT OR IGNORE INTO push_vapid(id,priv,pub) VALUES(1,?,?)", params![priv_bytes, pub_b64])?;
        Ok(())
    }

    /// Overwrites the VAPID keypair. Used only to recover from a corrupt stored key.
    pub fn replace_vapid(&self, priv_bytes: &[u8], pub_b64: &str) -> R<()> {
        self.c().execute("INSERT INTO push_vapid(id,priv,pub) VALUES(1,?,?) ON CONFLICT(id) DO UPDATE SET priv=excluded.priv, pub=excluded.pub", params![priv_bytes, pub_b64])?;
        Ok(())
    }

    /// Facts about one member, for the info card. The caller must be in the same server.
    pub fn member_info(&self, caller: i64, sid: i64, name: &str) -> R<MemberInfo> {
        let c = self.c();
        Self::role_of(&c, caller, sid)?;
        let row: Option<(i64, i64, i64, Option<i64>)> = c
            .query_row(
                "SELECT u.id, m.role, u.created, m.joined FROM users u JOIN members m ON m.user_id=u.id AND m.server_id=? WHERE u.username=?",
                params![sid, name.to_lowercase()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let (uid, role, created, joined) = row.ok_or(DbError::NotFound)?;
        let messages: i64 = c.query_row(
            "SELECT count(*) FROM messages m JOIN channels ch ON ch.id=m.channel_id WHERE ch.server_id=? AND m.author_id=? AND m.deleted=0",
            [sid, uid],
            |r| r.get(0),
        )?;
        Ok(MemberInfo { user_id: uid, username: name.to_lowercase(), role: role_from(role), account_created: created, joined: joined.unwrap_or(created), messages })
    }

    /// Usernames starting with `prefix` (case-insensitive), at most `limit`. Literal match, no LIKE wildcards.
    pub fn search_users(&self, prefix: &str, limit: usize) -> Vec<String> {
        let p = prefix.trim().trim_start_matches('@').to_lowercase();
        let c = self.c();
        let Ok(mut st) = c.prepare("SELECT username FROM users WHERE instr(username, ?1)=1 ORDER BY username LIMIT ?2") else { return vec![] };
        st.query_map(rusqlite::params![p, limit as i64], |r| r.get::<_, String>(0)).map(|it| it.filter_map(|x| x.ok()).collect()).unwrap_or_default()
    }

    pub fn uid_of(&self, username: &str) -> Option<i64> {
        self.c().query_row("SELECT id FROM users WHERE username=?", [username.to_lowercase()], |r| r.get(0)).optional().ok().flatten()
    }

    // ---- servers, channels, roles ----
    fn role_of(c: &Connection, uid: i64, sid: i64) -> R<Role> {
        let r: Option<i64> = c.query_row("SELECT role FROM members WHERE server_id=? AND user_id=?", [sid, uid], |r| r.get(0)).optional()?;
        r.map(role_from).ok_or(DbError::Forbidden)
    }

    pub fn create_server(&self, uid: i64, name: &str) -> R<i64> {
        let name = clean_name(name)?;
        let mut c = self.c();
        let tx = c.transaction()?;
        tx.execute("INSERT INTO servers(name) VALUES(?)", [&name])?;
        let sid = tx.last_insert_rowid();
        tx.execute("INSERT INTO members(server_id,user_id,role,joined) VALUES(?,?,0,?)", params![sid, uid, now()])?;
        tx.execute("INSERT INTO channels(server_id,name) VALUES(?,'general')", [sid])?;
        tx.commit()?;
        Ok(sid)
    }

    pub fn create_channel(&self, uid: i64, sid: i64, name: &str) -> R<i64> {
        let name = clean_name(name)?.to_lowercase().replace(' ', "-");
        let c = self.c();
        if Self::role_of(&c, uid, sid)? == Role::Member {
            return Err(DbError::Forbidden);
        }
        let n: i64 = c.query_row("SELECT count(*) FROM channels WHERE server_id=?", [sid], |r| r.get(0))?;
        if n >= 50 {
            return Err(DbError::Invalid("channel limit reached (50)".into()));
        }
        c.execute("INSERT INTO channels(server_id,name) VALUES(?,?)", params![sid, name])?;
        Ok(c.last_insert_rowid())
    }

    /// Rename a server and/or set its icon (`Some(None)` clears it). Admins and owners only.
    pub fn update_server(&self, uid: i64, sid: i64, name: Option<&str>, icon: Option<Option<&ServerIcon>>) -> R<()> {
        let name = name.map(clean_name).transpose()?;
        if let Some(Some(i)) = icon {
            i.validate().map_err(DbError::Invalid)?;
        }
        let c = self.c();
        if Self::role_of(&c, uid, sid)? == Role::Member {
            return Err(DbError::Forbidden);
        }
        if let Some(n) = name {
            c.execute("UPDATE servers SET name=? WHERE id=?", params![n, sid])?;
        }
        match icon {
            Some(Some(i)) => {
                c.execute("UPDATE servers SET icon_letter=?,icon_font=?,icon_fg=?,icon_bg=? WHERE id=?", params![i.letter, i.font, i.fg, i.bg, sid])?;
            }
            Some(None) => {
                c.execute("UPDATE servers SET icon_letter=NULL,icon_font=NULL,icon_fg=NULL,icon_bg=NULL WHERE id=?", [sid])?;
            }
            None => {}
        }
        Ok(())
    }

    pub fn create_invite(&self, uid: i64, sid: i64) -> R<String> {
        let c = self.c();
        Self::role_of(&c, uid, sid)?;
        let mut raw = [0u8; 6];
        rand::rngs::OsRng.fill_bytes(&mut raw);
        let code = hex(&raw);
        c.execute("INSERT INTO invites VALUES(?,?,?)", params![code, sid, uid])?;
        Ok(code)
    }

    pub fn join(&self, uid: i64, code: &str) -> R<i64> {
        let c = self.c();
        let sid: i64 = c.query_row("SELECT server_id FROM invites WHERE code=?", [code], |r| r.get(0)).optional()?.ok_or(DbError::NotFound)?;
        c.execute("INSERT OR IGNORE INTO members(server_id,user_id,role,joined) VALUES(?,?,2,?)", params![sid, uid, now()])?;
        Ok(sid)
    }

    pub fn leave(&self, uid: i64, sid: i64) -> R<()> {
        let c = self.c();
        if Self::role_of(&c, uid, sid)? == Role::Owner {
            return Err(DbError::Invalid("the owner cannot leave".into()));
        }
        c.execute("DELETE FROM members WHERE server_id=? AND user_id=?", [sid, uid])?;
        Ok(())
    }

    /// Owner only, and the caller must repeat the server's name. Removes the server with its channels, messages,
    /// categories, invites, webhooks and read marks. Returns the former members so they can be told.
    pub fn delete_server(&self, uid: i64, sid: i64, name: &str) -> R<Vec<i64>> {
        let mut c = self.c();
        if Self::role_of(&c, uid, sid)? != Role::Owner {
            return Err(DbError::Forbidden);
        }
        let actual: String = c.query_row("SELECT name FROM servers WHERE id=?", [sid], |r| r.get(0))?;
        if actual != name {
            return Err(DbError::Invalid("the name does not match".into()));
        }
        let members: Vec<i64> = {
            let mut st = c.prepare("SELECT user_id FROM members WHERE server_id=?")?;
            let rows = st.query_map([sid], |r| r.get(0))?;
            rows.collect::<Result<_, _>>()?
        };
        let tx = c.transaction()?;
        let chans = "SELECT id FROM channels WHERE server_id=?";
        tx.execute(&format!("DELETE FROM reads WHERE channel_id IN ({chans})"), [sid])?;
        tx.execute(&format!("DELETE FROM webhooks WHERE channel_id IN ({chans})"), [sid])?;
        tx.execute(&format!("DELETE FROM messages WHERE channel_id IN ({chans})"), [sid])?;
        for t in ["channels", "categories", "invites", "members"] {
            tx.execute(&format!("DELETE FROM {t} WHERE server_id=?"), [sid])?;
        }
        tx.execute("DELETE FROM servers WHERE id=?", [sid])?;
        tx.commit()?;
        Ok(members)
    }

    /// Owner can set admin/member; admins can only remove members. Returns affected server id users via members().
    pub fn set_role(&self, uid: i64, sid: i64, target: &str, role: Role) -> R<()> {
        let c = self.c();
        if Self::role_of(&c, uid, sid)? != Role::Owner || role == Role::Owner {
            return Err(DbError::Forbidden);
        }
        let t = c.query_row("SELECT id FROM users WHERE username=?", [target.to_lowercase()], |r| r.get::<_, i64>(0)).optional()?.ok_or(DbError::NotFound)?;
        let n = c.execute("UPDATE members SET role=? WHERE server_id=? AND user_id=? AND role<>0", params![role_i(&role), sid, t])?;
        if n == 0 { Err(DbError::NotFound) } else { Ok(()) }
    }

    pub fn kick(&self, uid: i64, sid: i64, target: &str) -> R<()> {
        let c = self.c();
        let mine = Self::role_of(&c, uid, sid)?;
        let t = c.query_row("SELECT id FROM users WHERE username=?", [target.to_lowercase()], |r| r.get::<_, i64>(0)).optional()?.ok_or(DbError::NotFound)?;
        let theirs = Self::role_of(&c, t, sid).map_err(|_| DbError::NotFound)?;
        if mine == Role::Member || role_i(&theirs) <= role_i(&mine) {
            return Err(DbError::Forbidden);
        }
        c.execute("DELETE FROM members WHERE server_id=? AND user_id=?", [sid, t])?;
        Ok(())
    }

    pub fn server_members(&self, sid: i64) -> Vec<i64> {
        let c = self.c();
        let mut s = match c.prepare("SELECT user_id FROM members WHERE server_id=?") { Ok(s) => s, Err(_) => return vec![] };
        s.query_map([sid], |r| r.get(0)).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    pub fn open_dm(&self, uid: i64, other: &str) -> R<(i64, i64)> {
        let o = self.uid_of(other).ok_or(DbError::NotFound)?;
        let mut c = self.c();
        // A DM with yourself is a notes-to-self channel: one member row. Match only single-member channels for it.
        let existing: Option<i64> = if o == uid {
            c.query_row("SELECT a.channel_id FROM dm_members a WHERE a.user_id=?1 AND (SELECT COUNT(*) FROM dm_members z WHERE z.channel_id=a.channel_id)=1", [uid], |r| r.get(0)).optional()?
        } else {
            c.query_row("SELECT a.channel_id FROM dm_members a JOIN dm_members b ON a.channel_id=b.channel_id WHERE a.user_id=? AND b.user_id=?", [uid, o], |r| r.get(0)).optional()?
        };
        if let Some(id) = existing {
            return Ok((id, o));
        }
        let tx = c.transaction()?;
        tx.execute("INSERT INTO channels(server_id,name) VALUES(NULL,'dm')", [])?;
        let id = tx.last_insert_rowid();
        tx.execute("INSERT INTO dm_members VALUES(?,?)", [id, uid])?;
        if o != uid {
            tx.execute("INSERT INTO dm_members VALUES(?,?)", [id, o])?;
        }
        tx.commit()?;
        Ok((id, o))
    }

    /// Users who can see a channel.
    pub fn channel_users(&self, cid: i64) -> Vec<i64> {
        let c = self.c();
        let sid: Option<Option<i64>> = c.query_row("SELECT server_id FROM channels WHERE id=?", [cid], |r| r.get(0)).optional().ok().flatten();
        let q = match sid {
            Some(Some(_)) => "SELECT user_id FROM members WHERE server_id=(SELECT server_id FROM channels WHERE id=?)",
            Some(None) => "SELECT user_id FROM dm_members WHERE channel_id=?",
            None => return vec![],
        };
        let mut s = match c.prepare(q) { Ok(s) => s, Err(_) => return vec![] };
        s.query_map([cid], |r| r.get(0)).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    /// Everyone who shares a server or a DM with `uid`, with usernames. They are the audience for presence.
    pub fn peers(&self, uid: i64) -> Vec<(i64, String)> {
        let c = self.c();
        let q = "SELECT u.id, u.username FROM users u WHERE u.id<>?1 AND (\
            EXISTS(SELECT 1 FROM members a JOIN members b ON a.server_id=b.server_id WHERE a.user_id=?1 AND b.user_id=u.id) OR \
            EXISTS(SELECT 1 FROM dm_members a JOIN dm_members b ON a.channel_id=b.channel_id WHERE a.user_id=?1 AND b.user_id=u.id))";
        let mut s = match c.prepare(q) { Ok(s) => s, Err(_) => return vec![] };
        s.query_map([uid], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    fn can_see(c: &Connection, uid: i64, cid: i64) -> bool {
        c.query_row(
            "SELECT 1 FROM channels ch WHERE ch.id=?1 AND ((ch.server_id IS NOT NULL AND EXISTS(SELECT 1 FROM members m WHERE m.server_id=ch.server_id AND m.user_id=?2)) OR (ch.server_id IS NULL AND EXISTS(SELECT 1 FROM dm_members d WHERE d.channel_id=ch.id AND d.user_id=?2)))",
            [cid, uid], |_| Ok(())).is_ok()
    }

    pub fn state(&self, uid: i64) -> R<State> {
        let c = self.c();
        let username: String = c.query_row("SELECT username FROM users WHERE id=?", [uid], |r| r.get(0))?;
        let chan = |c: &Connection, q: &str, key: i64| -> R<Vec<ChannelInfo>> {
            let mut s = c.prepare(q)?;
            let rows = s.query_map(params![key, uid], |r| {
                let id: i64 = r.get(0)?;
                Ok((id, r.get::<_, Option<i64>>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)?, r.get::<_, Option<i64>>(5)?))
            })?;
            rows.map(|x| { let (id, sid, name, unread, last, category) = x?; Ok(ChannelInfo { id, server_id: sid, name, unread, last_id: last, category }) }).collect()
        };
        let base = "SELECT ch.id,ch.server_id,ch.name,(SELECT count(*) FROM messages m WHERE m.channel_id=ch.id AND m.deleted=0 AND m.author_id<>?2 AND m.id>COALESCE((SELECT last_id FROM reads r WHERE r.user_id=?2 AND r.channel_id=ch.id),0)),COALESCE((SELECT max(id) FROM messages m WHERE m.channel_id=ch.id),0),ch.category_id FROM channels ch";
        let mut servers = vec![];
        let mut s = c.prepare("SELECT s.id,s.name,m.role FROM servers s JOIN members m ON m.server_id=s.id WHERE m.user_id=? ORDER BY s.id")?;
        let rows: Vec<(i64, String, i64)> = s.query_map([uid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        for (sid, name, role) in rows {
            let channels = chan(&c, &format!("{base} WHERE ch.server_id=?1 ORDER BY ch.id"), sid)?;
            let mut ms = c.prepare("SELECT u.username,m.role FROM members m JOIN users u ON u.id=m.user_id WHERE m.server_id=? ORDER BY m.role,u.username")?;
            let members = ms.query_map([sid], |r| Ok((r.get::<_, String>(0)?, role_from(r.get(1)?))))?.collect::<Result<_, _>>()?;
            let icon = c
                .query_row("SELECT icon_letter,icon_font,icon_fg,icon_bg FROM servers WHERE id=?", [sid], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?)))?;
            let icon = match icon {
                (Some(letter), Some(font), Some(fg), Some(bg)) => Some(ServerIcon { letter, font, fg, bg }),
                _ => None,
            };
            let mut cs = c.prepare("SELECT id,name FROM categories WHERE server_id=? ORDER BY id")?;
            let categories = cs.query_map([sid], |r| Ok(CategoryInfo { id: r.get(0)?, name: r.get(1)? }))?.collect::<Result<_, _>>()?;
            servers.push(ServerInfo { id: sid, name, role: role_from(role), channels, members, icon, categories });
        }
        let mut dms = chan(&c, &format!("{base} JOIN dm_members d ON d.channel_id=ch.id AND d.user_id=?1 WHERE ?2=?2 ORDER BY ch.id"), uid)?;
        for d in dms.iter_mut() {
            d.name = c.query_row("SELECT u.username FROM dm_members x JOIN users u ON u.id=x.user_id WHERE x.channel_id=? AND x.user_id<>?", [d.id, uid], |r| r.get(0)).optional()?.unwrap_or_else(|| username.clone());
        }
        Ok(State { username, servers, dms })
    }

    // ---- webhooks ----
    /// Admins and owners add a webhook to a server channel. It posts as a bot account named
    /// `name`, which joins the server as a plain member. Returns (id, secret); the secret is shown once.
    pub fn create_webhook(&self, uid: i64, cid: i64, name: &str) -> R<(i64, String)> {
        let bot = normalize_username(name).map_err(|e| DbError::Invalid(format!("webhook name: {e:?}")))?;
        let mut c = self.c();
        let sid = Self::channel_admin(&c, uid, cid)?;
        let mut raw = [0u8; 24];
        rand::rngs::OsRng.fill_bytes(&mut raw);
        let secret = hex(&raw);
        let tx = c.transaction()?;
        match tx.execute("INSERT INTO users(username,pass,created) VALUES(?,'!',?)", params![bot, now()]) {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == rusqlite::ErrorCode::ConstraintViolation => return Err(DbError::Conflict("name taken".into())),
            Err(e) => return Err(e.into()),
        }
        let bot_id = tx.last_insert_rowid();
        tx.execute("INSERT INTO members(server_id,user_id,role,joined) VALUES(?,?,2,?)", params![sid, bot_id, now()])?;
        tx.execute("INSERT INTO webhooks(channel_id,user_id,token_hash,created_by) VALUES(?,?,?,?)", params![cid, bot_id, hash_token(&secret), uid])?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        Ok((id, secret))
    }

    /// The bot user and channel for a webhook call, or NotFound when the id or secret is wrong.
    pub fn webhook_target(&self, id: i64, secret: &str) -> R<(i64, i64)> {
        let row: Option<(i64, i64, String)> = self.c().query_row("SELECT user_id,channel_id,token_hash FROM webhooks WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?;
        match row {
            Some((u, ch, h)) if h == hash_token(secret) => Ok((u, ch)),
            _ => Err(DbError::NotFound),
        }
    }

    pub fn delete_webhook(&self, uid: i64, id: i64) -> R<()> {
        let c = self.c();
        let cid: i64 = c.query_row("SELECT channel_id FROM webhooks WHERE id=?", [id], |r| r.get(0)).optional()?.ok_or(DbError::NotFound)?;
        Self::channel_admin(&c, uid, cid)?;
        c.execute("DELETE FROM webhooks WHERE id=?", [id])?;
        Ok(())
    }

    // ---- messages ----
    /// Idempotent on (author, client_id): a retry returns the stored message with `false`.
    pub fn insert_message(&self, uid: i64, cid: i64, client_id: &str, content: &str, reply_to: Option<i64>) -> R<(Message, bool)> {
        if content.trim().is_empty() || content.len() > MESSAGE_MAX_BYTES {
            return Err(DbError::Invalid(format!("message must be 1 to {MESSAGE_MAX_BYTES} bytes")));
        }
        if client_id.is_empty() || client_id.len() > 64 {
            return Err(DbError::Invalid("bad client_id".into()));
        }
        let c = self.c();
        if !Self::can_see(&c, uid, cid) {
            return Err(DbError::Forbidden);
        }
        if let Some(rt) = reply_to {
            let ok: Option<i64> = c.query_row("SELECT 1 FROM messages WHERE id=? AND channel_id=?", [rt, cid], |r| r.get(0)).optional()?;
            if ok.is_none() {
                return Err(DbError::Invalid("reply target not in this channel".into()));
            }
        }
        let n = c.execute("INSERT OR IGNORE INTO messages(channel_id,author_id,client_id,content,reply_to,created) VALUES(?,?,?,?,?,?)", params![cid, uid, client_id, content, reply_to, now()])?;
        let m = c.query_row(&format!("SELECT {MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.author_id=? AND m.client_id=?"), params![uid, client_id], row_msg)?;
        if m.channel_id != cid {
            return Err(DbError::Conflict("client_id already used for another channel".into()));
        }
        Ok((m, n == 1))
    }

    fn get(c: &Connection, id: i64) -> R<Message> {
        c.query_row(&format!("SELECT {MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.id=?"), [id], row_msg).optional()?.ok_or(DbError::NotFound)
    }

    pub fn edit_message(&self, uid: i64, id: i64, content: &str) -> R<Message> {
        if content.trim().is_empty() || content.len() > MESSAGE_MAX_BYTES {
            return Err(DbError::Invalid("bad message size".into()));
        }
        let c = self.c();
        let m = Self::get(&c, id)?;
        let author: i64 = c.query_row("SELECT author_id FROM messages WHERE id=?", [id], |r| r.get(0))?;
        if author != uid || m.deleted {
            return Err(DbError::Forbidden);
        }
        c.execute("UPDATE messages SET content=?,edited=? WHERE id=?", params![content, now(), id])?;
        Self::get(&c, id)
    }

    /// Authors delete their own; server owners and admins delete any message in their server.
    pub fn delete_message(&self, uid: i64, id: i64) -> R<i64> {
        let c = self.c();
        let (author, cid): (i64, i64) = c.query_row("SELECT author_id,channel_id FROM messages WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?.ok_or(DbError::NotFound)?;
        if author != uid {
            let sid: Option<i64> = c.query_row("SELECT server_id FROM channels WHERE id=?", [cid], |r| r.get(0))?;
            let ok = match sid { Some(s) => Self::role_of(&c, uid, s).map(|r| r != Role::Member).unwrap_or(false), None => false };
            if !ok {
                return Err(DbError::Forbidden);
            }
        }
        c.execute("UPDATE messages SET deleted=1 WHERE id=?", [id])?;
        Ok(cid)
    }

    pub fn history(&self, uid: i64, cid: i64, before: Option<i64>, limit: usize) -> R<Vec<Message>> {
        let c = self.c();
        if !Self::can_see(&c, uid, cid) {
            return Err(DbError::Forbidden);
        }
        let limit = limit.clamp(1, 100) as i64;
        let mut s = c.prepare(&format!("SELECT {MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id WHERE m.channel_id=? AND m.id<? ORDER BY m.id DESC LIMIT ?"))?;
        let mut v: Vec<Message> = s.query_map(params![cid, before.unwrap_or(i64::MAX), limit], row_msg)?.collect::<Result<_, _>>()?;
        v.reverse();
        Ok(v)
    }

    /// Messages with id > last_seen in channels the user can see. `gap` when truncated.
    pub fn since(&self, uid: i64, last_seen: i64) -> R<(Vec<Message>, bool)> {
        let c = self.c();
        let mut s = c.prepare(&format!(
            "SELECT {MSG_COLS} FROM messages m JOIN users u ON u.id=m.author_id JOIN channels ch ON ch.id=m.channel_id WHERE m.id>?1 AND ((ch.server_id IS NOT NULL AND EXISTS(SELECT 1 FROM members mb WHERE mb.server_id=ch.server_id AND mb.user_id=?2)) OR (ch.server_id IS NULL AND EXISTS(SELECT 1 FROM dm_members d WHERE d.channel_id=ch.id AND d.user_id=?2))) ORDER BY m.id LIMIT ?3"))?;
        let mut v: Vec<Message> = s.query_map(params![last_seen, uid, RESUME_LIMIT as i64 + 1], row_msg)?.collect::<Result<_, _>>()?;
        let gap = v.len() > RESUME_LIMIT;
        v.truncate(RESUME_LIMIT);
        Ok((v, gap))
    }

    pub fn mark_read(&self, uid: i64, cid: i64, upto: i64) -> R<()> {
        let c = self.c();
        if !Self::can_see(&c, uid, cid) {
            return Err(DbError::Forbidden);
        }
        c.execute("INSERT INTO reads VALUES(?1,?2,?3) ON CONFLICT(user_id,channel_id) DO UPDATE SET last_id=max(last_id,?3)", [uid, cid, upto])?;
        Ok(())
    }

    pub fn username_of(&self, uid: i64) -> Option<String> {
        self.c().query_row("SELECT username FROM users WHERE id=?", [uid], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn can_access(&self, uid: i64, cid: i64) -> bool {
        Self::can_see(&self.c(), uid, cid)
    }

    fn channel_admin(c: &Connection, uid: i64, cid: i64) -> R<i64> {
        let sid: Option<Option<i64>> = c.query_row("SELECT server_id FROM channels WHERE id=?", [cid], |r| r.get(0)).optional()?;
        let sid = sid.flatten().ok_or(DbError::NotFound)?;
        if Self::role_of(c, uid, sid)? == Role::Member {
            return Err(DbError::Forbidden);
        }
        Ok(sid)
    }

    /// Admins and owners rename a server channel.
    pub fn rename_channel(&self, uid: i64, cid: i64, name: &str) -> R<i64> {
        let name = clean_name(name)?.to_lowercase().replace(' ', "-");
        let c = self.c();
        let sid = Self::channel_admin(&c, uid, cid)?;
        c.execute("UPDATE channels SET name=? WHERE id=?", params![name, cid])?;
        Ok(sid)
    }

    /// Admins and owners delete a server channel and its messages. A server keeps at least one channel.
    pub fn delete_channel(&self, uid: i64, cid: i64) -> R<i64> {
        let mut c = self.c();
        let sid = Self::channel_admin(&c, uid, cid)?;
        let n: i64 = c.query_row("SELECT count(*) FROM channels WHERE server_id=?", [sid], |r| r.get(0))?;
        if n <= 1 {
            return Err(DbError::Invalid("a server needs at least one channel".into()));
        }
        let tx = c.transaction()?;
        tx.execute("DELETE FROM reads WHERE channel_id=?", [cid])?;
        tx.execute("DELETE FROM messages WHERE channel_id=?", [cid])?;
        tx.execute("DELETE FROM channels WHERE id=?", [cid])?;
        tx.commit()?;
        Ok(sid)
    }

    // ---- categories ----
    fn category_admin(c: &Connection, uid: i64, cat: i64) -> R<i64> {
        let sid: i64 = c.query_row("SELECT server_id FROM categories WHERE id=?", [cat], |r| r.get(0)).optional()?.ok_or(DbError::NotFound)?;
        if Self::role_of(c, uid, sid)? == Role::Member {
            return Err(DbError::Forbidden);
        }
        Ok(sid)
    }

    pub fn create_category(&self, uid: i64, sid: i64, name: &str) -> R<i64> {
        let name = clean_name(name)?;
        let c = self.c();
        if Self::role_of(&c, uid, sid)? == Role::Member {
            return Err(DbError::Forbidden);
        }
        let n: i64 = c.query_row("SELECT count(*) FROM categories WHERE server_id=?", [sid], |r| r.get(0))?;
        if n >= 20 {
            return Err(DbError::Invalid("category limit reached (20)".into()));
        }
        c.execute("INSERT INTO categories(server_id,name) VALUES(?,?)", params![sid, name])?;
        Ok(c.last_insert_rowid())
    }

    pub fn rename_category(&self, uid: i64, cat: i64, name: &str) -> R<i64> {
        let name = clean_name(name)?;
        let c = self.c();
        let sid = Self::category_admin(&c, uid, cat)?;
        c.execute("UPDATE categories SET name=? WHERE id=?", params![name, cat])?;
        Ok(sid)
    }

    /// Deleting a category keeps its channels; they move to the top level.
    pub fn delete_category(&self, uid: i64, cat: i64) -> R<i64> {
        let mut c = self.c();
        let sid = Self::category_admin(&c, uid, cat)?;
        let tx = c.transaction()?;
        tx.execute("UPDATE channels SET category_id=NULL WHERE category_id=?", [cat])?;
        tx.execute("DELETE FROM categories WHERE id=?", [cat])?;
        tx.commit()?;
        Ok(sid)
    }

    /// Put a channel under a category of the same server, or `None` for the top level.
    pub fn set_channel_category(&self, uid: i64, cid: i64, cat: Option<i64>) -> R<i64> {
        let c = self.c();
        let sid = Self::channel_admin(&c, uid, cid)?;
        if let Some(k) = cat {
            let ok: bool = c.prepare("SELECT 1 FROM categories WHERE id=? AND server_id=?")?.exists(params![k, sid])?;
            if !ok {
                return Err(DbError::Invalid("category is not in this server".into()));
            }
        }
        c.execute("UPDATE channels SET category_id=? WHERE id=?", params![cat, cid])?;
        Ok(sid)
    }

    pub fn channel_server(&self, cid: i64) -> Option<i64> {
        self.c().query_row("SELECT server_id FROM channels WHERE id=?", [cid], |r| r.get(0)).optional().ok().flatten().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Db {
        Db::open(":memory:").unwrap()
    }

    #[test]
    fn user_search_is_prefix_literal_and_case_insensitive() {
        let d = db();
        for u in ["alice", "alan", "bob_x", "bobby"] {
            d.register(u, "password1").unwrap();
        }
        assert_eq!(d.search_users("al", 8), vec!["alan", "alice"]);
        assert_eq!(d.search_users("@AL", 8), vec!["alan", "alice"]);
        assert_eq!(d.search_users("bob_", 8), vec!["bob_x"], "underscore is literal, not a wildcard");
        assert_eq!(d.search_users("al", 1).len(), 1);
        assert!(d.search_users("zz", 8).is_empty());
    }

    #[test]
    fn server_settings_are_admin_only_validated_and_shared() {
        let d = db();
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        let sid = d.create_server(a, "Home").unwrap();
        let code = d.create_invite(a, sid).unwrap();
        d.join(b, &code).unwrap();
        let icon = ServerIcon { letter: "H".into(), font: "serif".into(), fg: "#ffffff".into(), bg: "#224466".into() };
        assert!(matches!(d.update_server(b, sid, Some("Hacked"), None), Err(DbError::Forbidden)));
        d.update_server(a, sid, Some("Casa"), Some(Some(&icon))).unwrap();
        let seen = d.state(b).unwrap().servers.into_iter().find(|s| s.id == sid).unwrap();
        assert_eq!(seen.name, "Casa");
        assert_eq!(seen.icon.as_ref(), Some(&icon), "members see the same icon");
        for bad in [("", "sans", "#ffffff", "#000000"), ("HH", "sans", "#ffffff", "#000000"), ("H", "comic", "#ffffff", "#000000"), ("H", "sans", "red", "#000000")] {
            let i = ServerIcon { letter: bad.0.into(), font: bad.1.into(), fg: bad.2.into(), bg: bad.3.into() };
            assert!(d.update_server(a, sid, None, Some(Some(&i))).is_err(), "{bad:?}");
        }
        d.update_server(a, sid, None, Some(None)).unwrap();
        assert!(d.state(a).unwrap().servers[0].icon.is_none());
        assert_eq!(d.state(a).unwrap().servers[0].name, "Casa");
    }

    #[test]
    fn categories_group_channels_and_are_admin_only() {
        let d = db();
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        let sid = d.create_server(a, "hq").unwrap();
        let code = d.create_invite(a, sid).unwrap();
        d.join(b, &code).unwrap();
        assert!(d.create_category(b, sid, "Text").is_err(), "members cannot");
        let cat = d.create_category(a, sid, "Text").unwrap();
        let ch = d.state(a).unwrap().servers[0].channels[0].id;
        d.set_channel_category(a, ch, Some(cat)).unwrap();
        let st = d.state(b).unwrap();
        assert_eq!(st.servers[0].categories.len(), 1);
        assert_eq!(st.servers[0].channels[0].category, Some(cat));
        d.rename_category(a, cat, "Chat").unwrap();
        assert_eq!(d.state(a).unwrap().servers[0].categories[0].name, "Chat");
        d.delete_category(a, cat).unwrap();
        let st = d.state(a).unwrap();
        assert!(st.servers[0].categories.is_empty());
        assert_eq!(st.servers[0].channels[0].category, None, "channel survives at top level");
    }

    #[test]
    fn channels_rename_and_delete_are_admin_only_and_keep_one() {
        let d = db();
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        let sid = d.create_server(a, "Home").unwrap();
        let code = d.create_invite(a, sid).unwrap();
        d.join(b, &code).unwrap();
        let dev = d.create_channel(a, sid, "dev").unwrap();
        let general = d.state(a).unwrap().servers[0].channels[0].id;
        assert!(matches!(d.rename_channel(b, dev, "x"), Err(DbError::Forbidden)));
        assert!(matches!(d.delete_channel(b, dev), Err(DbError::Forbidden)));
        assert_eq!(d.rename_channel(a, dev, "Dev Talk").unwrap(), sid);
        assert!(d.state(b).unwrap().servers[0].channels.iter().any(|c| c.name == "dev-talk"));
        assert!(d.rename_channel(a, dev, "  ").is_err());
        d.delete_channel(a, dev).unwrap();
        assert_eq!(d.state(a).unwrap().servers[0].channels.len(), 1);
        assert!(d.delete_channel(a, general).is_err(), "last channel stays");
        let (dm, _) = d.open_dm(a, "bob").unwrap();
        assert!(d.delete_channel(a, dm).is_err(), "DMs are not server channels");
    }

    #[test]
    fn dm_with_yourself_is_a_stable_notes_channel() {
        let d = db();
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        let (bob_dm, _) = d.open_dm(a, "bob").unwrap();
        let (me1, _) = d.open_dm(a, "alice").unwrap();
        let (me2, _) = d.open_dm(a, "Alice").unwrap();
        assert_ne!(me1, bob_dm, "self DM must not reuse a DM with someone else");
        assert_eq!(me1, me2);
        assert_eq!(d.open_dm(a, "bob").unwrap().0, bob_dm);
        assert_eq!(d.open_dm(b, "alice").unwrap().0, bob_dm);
        let st = d.state(a).unwrap();
        assert!(st.dms.iter().any(|x| x.id == me1 && x.name == "alice"));
    }

    #[test]
    fn appearance_is_validated_per_account_and_last_write_wins() {
        let d = db();
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        assert_eq!(d.appearance(a).unwrap(), None);
        d.set_appearance(a, "amoled", "pill", "#D897B8").unwrap();
        d.set_appearance(a, "dark", "sharp", "").unwrap();
        let x = d.appearance(a).unwrap().unwrap();
        assert_eq!((x.theme.as_str(), x.shape.as_str(), x.accent.as_str()), ("dark", "sharp", ""));
        assert_eq!(d.appearance(b).unwrap(), None, "other accounts are untouched");
        d.set_appearance(b, "light", "rounded", "#D897B8").unwrap();
        assert_eq!(d.appearance(b).unwrap().unwrap().accent, "#d897b8", "hex is stored lowercase");
        for (t, s, c) in [("neon", "pill", ""), ("dark", "blob", ""), ("dark", "pill", "red"), ("dark", "pill", "#12345"), ("dark", "pill", "#12345g")] {
            assert!(d.set_appearance(a, t, s, c).is_err(), "{t} {s} {c}");
        }
    }

    #[test]
    fn push_endpoints_are_validated_stored_moved_and_capped() {
        let d = db();
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        assert!(matches!(d.add_push(a, "sms", "https://x.example/1", None, None), Err(DbError::Invalid(_))));
        assert!(matches!(d.add_push(a, "unifiedpush", "ftp://x.example/1", None, None), Err(DbError::Invalid(_))));
        assert!(matches!(d.add_push(a, "webpush", "https://x.example/1", None, None), Err(DbError::Invalid(_))));
        d.add_push(a, "unifiedpush", "https://ntfy.example/up1", None, None).unwrap();
        d.add_push(a, "webpush", "https://push.example/w1", Some("BKey"), Some("auth")).unwrap();
        assert_eq!(d.push_targets(&[a]).unwrap().len(), 2);
        assert_eq!(d.push_targets(&[b]).unwrap().len(), 0);
        // the same endpoint registered by another user moves to that user
        d.add_push(b, "unifiedpush", "https://ntfy.example/up1", None, None).unwrap();
        assert_eq!(d.push_targets(&[a]).unwrap().len(), 1);
        assert_eq!(d.push_targets(&[b]).unwrap().len(), 1);
        d.forget_push("https://ntfy.example/up1").unwrap();
        assert_eq!(d.push_targets(&[b]).unwrap().len(), 0);
        d.remove_push(a, "https://push.example/w1").unwrap();
        assert_eq!(d.push_targets(&[a]).unwrap().len(), 0);
        for i in 0..MAX_PUSH_PER_USER {
            d.add_push(a, "unifiedpush", &format!("https://n.example/{i}"), None, None).unwrap();
        }
        assert!(matches!(d.add_push(a, "unifiedpush", "https://n.example/extra", None, None), Err(DbError::Conflict(_))));
    }

    #[test]
    fn vapid_key_is_stored_once() {
        let d = db();
        assert_eq!(d.vapid().unwrap(), None);
        d.set_vapid(&[7u8; 32], "pubone").unwrap();
        d.set_vapid(&[9u8; 32], "pubtwo").unwrap();
        assert_eq!(d.vapid().unwrap(), Some((vec![7u8; 32], "pubone".to_string())));
    }

    #[test]
    fn username_rules_enforced_on_register() {
        let d = db();
        assert!(matches!(d.register("ab", "password1"), Err(DbError::Invalid(_))));
        assert!(matches!(d.register(&"a".repeat(33), "password1"), Err(DbError::Invalid(_))));
        assert!(matches!(d.register("bad name", "password1"), Err(DbError::Invalid(_))));
        assert!(matches!(d.register("okname", "short"), Err(DbError::Invalid(_))));
        d.register("Alice", "password1").unwrap();
        assert!(matches!(d.register("ALICE", "password1"), Err(DbError::Conflict(_))), "case-insensitive uniqueness");
    }

    #[test]
    fn login_and_revoke() {
        let d = db();
        d.register("alice", "password1").unwrap();
        assert_eq!(d.login("alice", "wrongpass1"), Err(DbError::Auth));
        assert_eq!(d.login("nobody", "password1"), Err(DbError::Auth));
        let t = d.login("ALICE", "password1").unwrap();
        assert_eq!(d.user_for_token(&t).unwrap().1, "alice");
        d.revoke(&t).unwrap();
        assert!(d.user_for_token(&t).is_none());
    }

    fn two_users(d: &Db) -> (i64, i64, i64, i64) {
        d.register("alice", "password1").unwrap();
        d.register("bob", "password1").unwrap();
        let (a, b) = (d.uid_of("alice").unwrap(), d.uid_of("bob").unwrap());
        let sid = d.create_server(a, "home").unwrap();
        let code = d.create_invite(a, sid).unwrap();
        d.join(b, &code).unwrap();
        let cid = d.state(a).unwrap().servers[0].channels[0].id;
        (a, b, sid, cid)
    }

    #[test]
    fn send_is_idempotent() {
        let d = db();
        let (a, _, _, cid) = two_users(&d);
        let (m1, new1) = d.insert_message(a, cid, "c1", "hello", None).unwrap();
        let (m2, new2) = d.insert_message(a, cid, "c1", "hello", None).unwrap();
        assert!(new1 && !new2);
        assert_eq!(m1.id, m2.id);
        assert_eq!(d.history(a, cid, None, 50).unwrap().len(), 1);
    }

    #[test]
    fn resume_returns_only_missed_and_flags_gap() {
        let d = db();
        let (a, b, _, cid) = two_users(&d);
        for i in 0..5 {
            d.insert_message(a, cid, &format!("c{i}"), "x", None).unwrap();
        }
        let (v, gap) = d.since(b, 3).unwrap();
        assert_eq!(v.iter().map(|m| m.id).collect::<Vec<_>>(), vec![4, 5]);
        assert!(!gap);
        for i in 5..(RESUME_LIMIT + 10) {
            d.insert_message(a, cid, &format!("c{i}"), "x", None).unwrap();
        }
        let (v, gap) = d.since(b, 0).unwrap();
        assert_eq!(v.len(), RESUME_LIMIT);
        assert!(gap);
    }

    #[test]
    fn access_control_and_roles() {
        let d = db();
        let (a, b, sid, cid) = two_users(&d);
        d.register("eve", "password1").unwrap();
        let e = d.uid_of("eve").unwrap();
        assert_eq!(d.insert_message(e, cid, "x", "hi", None).unwrap_err(), DbError::Forbidden);
        assert_eq!(d.history(e, cid, None, 10).unwrap_err(), DbError::Forbidden);
        assert_eq!(d.create_channel(b, sid, "nope").unwrap_err(), DbError::Forbidden);
        d.set_role(a, sid, "bob", Role::Admin).unwrap();
        d.create_channel(b, sid, "Dev Talk").unwrap();
        let (m, _) = d.insert_message(a, cid, "k", "hello", None).unwrap();
        assert!(d.edit_message(b, m.id, "hacked").is_err());
        d.delete_message(b, m.id).unwrap();
        assert!(d.history(a, cid, None, 10).unwrap()[0].deleted);
    }

    #[test]
    fn dm_and_unread() {
        let d = db();
        let (a, b, _, _) = two_users(&d);
        let (dm, _) = d.open_dm(a, "BOB").unwrap();
        assert_eq!(d.open_dm(b, "alice").unwrap().0, dm, "same DM from either side");
        let (m, _) = d.insert_message(a, dm, "z", "yo", None).unwrap();
        let st = d.state(b).unwrap();
        assert_eq!((st.dms[0].name.as_str(), st.dms[0].unread), ("alice", 1));
        d.mark_read(b, dm, m.id).unwrap();
        assert_eq!(d.state(b).unwrap().dms[0].unread, 0);
    }

    #[test]
    fn member_card() {
        let d = db();
        let (a, b, sid, cid) = two_users(&d);
        d.insert_message(b, cid, "m1", "hi", None).unwrap();
        d.insert_message(b, cid, "m2", "again", None).unwrap();
        let m = d.member_info(a, sid, "BOB").unwrap();
        assert_eq!((m.username.as_str(), m.role.clone(), m.messages), ("bob", Role::Member, 2));
        assert!(m.joined > 0 && m.account_created > 0);
        assert_eq!(d.member_info(a, sid, "alice").unwrap().role, Role::Owner);
        assert!(matches!(d.member_info(a, sid, "nobody"), Err(DbError::NotFound)));
        d.register("eve", "password1").unwrap();
        let e = d.uid_of("eve").unwrap();
        assert!(matches!(d.member_info(e, sid, "bob"), Err(DbError::Forbidden)), "outsiders see nothing");
    }
}
