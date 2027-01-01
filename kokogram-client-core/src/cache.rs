//! Local SQLite store: the message history (with FTS5), the outbox, sealed crypto state and a small
//! key-value table. The server keeps no history, so this database is the only copy on this device.
//! One connection behind a mutex; everything here is a short query.
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;

/// Bump only for a change that cannot be added as a new table: older databases are dropped, not migrated,
/// and that costs a user their history. Tables added since version 3 live in `EXTRA` and are created in place.
const SCHEMA_VERSION: i64 = 3;

/// Pictures and profile pictures, then group sender keys. Created if missing on every open, so adding them kept existing histories.
/// `group_out` is our own sending session per group, `group_shared` records which devices were given its key,
/// `group_in` holds the sessions other devices sent us.
const EXTRA: &str = "
CREATE TABLE IF NOT EXISTS group_out(chat_id INTEGER PRIMARY KEY, pickle TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS group_shared(chat_id INTEGER NOT NULL, username TEXT NOT NULL, device INTEGER NOT NULL, session_id TEXT NOT NULL, PRIMARY KEY(chat_id, username, device, session_id));
CREATE TABLE IF NOT EXISTS pictures(message_id INTEGER PRIMARY KEY, mime TEXT NOT NULL, w INTEGER NOT NULL, h INTEGER NOT NULL, data BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS avatars(username TEXT PRIMARY KEY, ts INTEGER NOT NULL, mime TEXT, w INTEGER, h INTEGER, data BLOB);
CREATE TABLE IF NOT EXISTS names(username TEXT PRIMARY KEY, ts INTEGER NOT NULL, name TEXT);
CREATE TABLE IF NOT EXISTS group_in(chat_id INTEGER NOT NULL, username TEXT NOT NULL, device INTEGER NOT NULL, session_id TEXT NOT NULL, pickle TEXT NOT NULL, PRIMARY KEY(chat_id, username, device, session_id));
";

const SCHEMA: &str = "
CREATE TABLE kv(k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE messages(id INTEGER PRIMARY KEY AUTOINCREMENT, chat_id INTEGER NOT NULL, author TEXT NOT NULL, client_id TEXT NOT NULL, content TEXT NOT NULL, reply_to INTEGER, created INTEGER NOT NULL, edited INTEGER, deleted INTEGER NOT NULL DEFAULT 0, UNIQUE(chat_id, author, client_id));
CREATE INDEX msg_ch ON messages(chat_id, id);
CREATE VIRTUAL TABLE msg_fts USING fts5(content, content='messages', content_rowid='id');
CREATE TRIGGER msg_ai AFTER INSERT ON messages BEGIN INSERT INTO msg_fts(rowid, content) VALUES(new.id, new.content); END;
CREATE TRIGGER msg_ad AFTER DELETE ON messages BEGIN INSERT INTO msg_fts(msg_fts, rowid, content) VALUES('delete', old.id, old.content); END;
CREATE TRIGGER msg_au AFTER UPDATE ON messages BEGIN INSERT INTO msg_fts(msg_fts, rowid, content) VALUES('delete', old.id, old.content); INSERT INTO msg_fts(rowid, content) VALUES(new.id, new.content); END;
CREATE TABLE outbox(client_id TEXT PRIMARY KEY, chat_id INTEGER NOT NULL, kind TEXT NOT NULL, content TEXT NOT NULL, reply_to INTEGER, payload TEXT NOT NULL, prepared TEXT, created INTEGER NOT NULL);
CREATE TABLE sessions(username TEXT NOT NULL, device INTEGER NOT NULL, identity TEXT NOT NULL, pickle TEXT NOT NULL, PRIMARY KEY(username, device));
CREATE TABLE pins(username TEXT NOT NULL, device INTEGER NOT NULL, identity TEXT NOT NULL, PRIMARY KEY(username, device));
CREATE TABLE reads(chat_id INTEGER PRIMARY KEY, upto INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS peer_reads(chat_id INTEGER NOT NULL, username TEXT NOT NULL, upto INTEGER NOT NULL, PRIMARY KEY(chat_id, username));
CREATE TABLE processed(id INTEGER PRIMARY KEY);
";

/// A message waiting for the server to take it, as the UI shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct OutboxItem {
    pub client_id: String,
    pub chat_id: i64,
    pub content: String,
    pub reply_to: Option<i64>,
    /// True when the server refused it. A refused message stays here so the screen can say so and offer a retry; it is
    /// not tried again on its own, because a refusal that will not change is not something a retry fixes.
    pub failed: bool,
    /// Whether this file ever recorded the row as prepared: 'prepared', 'unprepared', 'queued' or 'unknown'. Only
    /// 'unprepared' is a fact the screen has words for; the other three are drawn exactly as they were before this field.
    pub prep: String,
}

/// An outbox row as the sender sees it: a message or one of the invisible control kinds.
#[derive(Debug, Clone, PartialEq)]
pub struct OutRow {
    pub client_id: String,
    pub chat_id: i64,
    pub kind: String,
    pub content: String,
    pub reply_to: Option<i64>,
    /// The plaintext payload that gets sealed once per device.
    pub payload: String,
    /// The sealed envelopes as JSON, once made. Retries resend these instead of encrypting again.
    pub prepared: Option<String>,
}

/// A message in the local history. `id` is local to this device and orders the chat.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: i64,
    pub chat_id: i64,
    pub author: String,
    pub client_id: String,
    pub content: String,
    pub reply_to: Option<i64>,
    pub created: i64,
    pub edited: Option<i64>,
    pub deleted: bool,
}

/// A decoded picture: the bytes of a bounded PNG, JPEG or WebP file and its verified size in pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub mime: String,
    pub bytes: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

/// The largest picture kept, the same cap the server puts on a send.
const PICTURE_MAX: usize = 6 * 1024 * 1024;
const PICTURE_MAX_SIDE: u32 = 4096;
const PICTURE_MAX_PIXELS: u64 = 16 * 1024 * 1024;

/// Check the real image header before any UI decoder sees the bytes. The width and height in an
/// encrypted payload are hints from another client, not a memory-safety boundary.
fn image_dimensions(mime: &str, bytes: &[u8]) -> Option<(u32, u32)> {
    use image::{ImageDecoder, ImageReader, Limits};
    use std::io::Cursor;

    let expected = match mime {
        "image/png" => image::ImageFormat::Png,
        "image/jpeg" => image::ImageFormat::Jpeg,
        "image/webp" => image::ImageFormat::WebP,
        _ => return None,
    };
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    if reader.format()? != expected {
        return None;
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(PICTURE_MAX_SIDE);
    limits.max_image_height = Some(PICTURE_MAX_SIDE);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader.into_decoder().ok()?;
    let dimensions = decoder.dimensions();
    (dimensions.0 > 0 && dimensions.1 > 0 && (dimensions.0 as u64) * (dimensions.1 as u64) <= PICTURE_MAX_PIXELS).then_some(dimensions)
}

impl Picture {
    /// Decodes a picture off the wire. A kind of file we do not draw, or one too large, is dropped.
    pub(crate) fn from_wire(i: crate::e2e::Image) -> Option<Picture> {
        use base64::Engine as _;
        if !matches!(i.mime.as_str(), "image/png" | "image/jpeg" | "image/webp") || i.data.len() > PICTURE_MAX * 4 / 3 + 4 {
            return None;
        }
        let bytes = base64::engine::general_purpose::STANDARD.decode(i.data.as_bytes()).ok()?;
        if bytes.is_empty() || bytes.len() > PICTURE_MAX {
            return None;
        }
        let (w, h) = image_dimensions(&i.mime, &bytes)?;
        Some(Picture { mime: i.mime, bytes, w, h })
    }
}

pub struct Cache(Mutex<Connection>, [u8; 32]);

/// A queued payload is sealed before it reaches the disk. The marker says which rows are sealed, so a database written
/// by a build that stored them in the clear still opens: those rows are read as they are and re-sealed on the way in.
const SEALED: &str = kokogram_crypto::seal::PREFIX;
/// The record that says this file's queue was sealed, written only when the file itself holds no unsealed text.
const QUEUE_SEALED: &str = "queue-sealed";

fn row_msg(r: &rusqlite::Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        chat_id: r.get(1)?,
        author: r.get(2)?,
        client_id: r.get(3)?,
        content: r.get(4)?,
        reply_to: r.get(5)?,
        created: r.get(6)?,
        edited: r.get(7)?,
        deleted: r.get::<_, i64>(8)? != 0,
    })
}

const COLS: &str = "id,chat_id,author,client_id,content,reply_to,created,edited,deleted";

/// Turns user text into a safe FTS5 query: every word quoted, the last one a prefix match.
pub fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q.split_whitespace().map(|w| format!("\"{}\"", w.replace('"', "\"\""))).collect();
    let last = words.len().checked_sub(1)?;
    Some(words.iter().enumerate().map(|(i, w)| if i == last { format!("{w}*") } else { w.clone() }).collect::<Vec<_>>().join(" "))
}

impl Cache {
    pub fn open(path: &str) -> rusqlite::Result<Cache> {
        // Its own key, thrown away with the process: a test or an in-memory cache gets the same sealing as a real one, so
        // nothing is exercised on a path the shipped build does not take.
        let mut key = [0u8; 32];
        let _ = getrandom::fill(&mut key);
        Self::open_with_key(path, key)
    }

    /// The same database, sealed with the key the caller keeps for its crypto state: a copied database file then opens
    /// nothing, which is the guarantee `docs/crypto.md` describes and the outbox used to be the exception to.
    pub fn open_with_key(path: &str, storage_key: [u8; 32]) -> rusqlite::Result<Cache> {
        // The queue holds message text in the clear until it is sealed for its devices, so the database is created
        // owner-only rather than with whatever the process's umask happens to be. The app's own data directory is already
        // 0700, but the file mode is the second lock and the only one that travels with the file: a copy, a backup, a
        // database put somewhere else by KOKOGRAM_DB. SQLite gives the WAL and shared-memory files the database's
        // permissions, so this happens before the connection opens, and an older database is corrected here.
        #[cfg(unix)]
        if path != ":memory:" {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let p = std::path::Path::new(path);
            let _ = std::fs::OpenOptions::new().write(true).create(true).mode(0o600).open(p);
            let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
        }
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        c.pragma_update(None, "cache_size", -1000)?;
        let have: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if have != SCHEMA_VERSION {
            let tables: Vec<String> = {
                let mut s = c.prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name NOT LIKE 'msg_fts_%'")?;
                let rows = s.query_map([], |r| r.get(0))?;
                rows.collect::<Result<_, _>>()?
            };
            for t in tables {
                c.execute_batch(&format!("DROP TABLE IF EXISTS \"{t}\""))?;
            }
            c.execute_batch(SCHEMA)?;
            c.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        c.execute_batch(EXTRA)?;
        // Additive, so an existing install keeps its history: the version check above drops every table when the schema
        // number moves, which is why a column added since then is added in place instead.
        let has_failed: bool = c
            .prepare("SELECT 1 FROM pragma_table_info('outbox') WHERE name='failed'")
            .and_then(|mut s| s.exists([]))
            .unwrap_or(false);
        if !has_failed {
            let _ = c.execute("ALTER TABLE outbox ADD COLUMN failed INTEGER NOT NULL DEFAULT 0", []);
        }
        // Why a row is waiting, when the reason is not "the network is down": today, that the person it is for has no
        // device yet. Its own column rather than a sentence in `failed`, because a wait is not a failure: the row is still
        // queued, it goes the moment the reason stops being true, and the screen draws it as waiting.
        let has_waiting: bool = c
            .prepare("SELECT 1 FROM pragma_table_info('outbox') WHERE name='waiting'")
            .and_then(|mut s| s.exists([]))
            .unwrap_or(false);
        if !has_waiting {
            let _ = c.execute("ALTER TABLE outbox ADD COLUMN waiting TEXT", []);
        }
        // Whether this file ever recorded the row as prepared, which is a different fact from whether it is on its way.
        //
        // The third state is not laziness. A row that exists when this column arrives cannot be asked what it is: the file
        // holds no answer, and a migration that picked "prepared" would say a message is on its way when nothing prepared
        // it, while one that picked "unprepared" would tell a person their message could not be prepared when it may be
        // queued and fine. So it stays 'unknown', which draws exactly as it did before this column existed - "sending",
        // with nothing to press - until the row is next written, and then it is a real state. Do not "simplify" this by
        // choosing a side in the migration.
        //
        // The four values:
        //   'unknown'    written before this column existed. Nothing is claimed.
        //   'queued'     enqueued by a build that knows this column, not tried yet. Nothing is claimed either: the flush is
        //                about to try it, and a row that has not been tried has not failed.
        //   'unprepared' the flush went to prepare it and this file cannot say it was prepared. This is the state the
        //                screen has a sentence for, and the only one that offers to discard.
        //   'prepared'   the sealed envelopes are in this file, so the only thing left is the server's answer.
        let has_prep: bool = c
            .prepare("SELECT 1 FROM pragma_table_info('outbox') WHERE name='prep'")
            .and_then(|mut s| s.exists([]))
            .unwrap_or(false);
        if !has_prep {
            let _ = c.execute("ALTER TABLE outbox ADD COLUMN prep TEXT NOT NULL DEFAULT 'unknown'", []);
        }
        let cache = Cache(Mutex::new(c), storage_key);
        cache.reseal_payloads();
        // A file that cannot say it was sealed is compacted once before it is allowed to. A row that was deleted
        // without ever being sealed leaves its words in a free page, where no query finds them and grep does: the drive
        // that produced the unsealed-queue notice found exactly that - the record said sealed, the outbox was empty, and
        // the words were still in the file. "No unsealed rows" is not "no unsealed text", and the record may only be
        // written about the file, not about the table.
        if cache.kv_get(QUEUE_SEALED).is_none() {
            let _ = cache.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
            let _ = cache.c().execute_batch("VACUUM");
            let _ = cache.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
        // The record a screen reads. Written when the file holds no unsealed text and removed when it does, so "the
        // record is missing" and "the file is not sealed" are the same answer to the person, which is the safe one.
        if cache.plaintext_rows() == 0 {
            cache.kv_set(QUEUE_SEALED, "1");
        } else {
            cache.kv_delete(QUEUE_SEALED);
        }
        Ok(cache)
    }

    /// The subkey for the outbox. The derivation lives in the crypto crate with the rest of the construction, because
    /// the browser seals its queue with the same function through the wasm build.
    fn payload_key(&self) -> [u8; 32] {
        kokogram_crypto::seal::payload_key(&self.1)
    }

    /// A queued payload as it goes to disk. Empty stays empty: a group-key row has no text to protect.
    fn seal_payload(&self, plain: &str) -> String {
        if plain.is_empty() {
            return String::new();
        }
        let mut nonce = [0u8; kokogram_crypto::seal::NONCE_LEN];
        if getrandom::fill(&mut nonce).is_err() {
            // No randomness means no sealed payload; storing it in the clear would be the fault this exists to stop, so
            // the row keeps a marker that reads back as empty rather than as text. The send then fails loudly in prepare().
            eprintln!("kokogram: no randomness for the outbox payload nonce");
            return String::new();
        }
        match kokogram_crypto::seal::seal(&self.payload_key(), &nonce, plain) {
            Some(sealed) => sealed,
            None => {
                eprintln!("kokogram: a queued message could not be sealed");
                String::new()
            }
        }
    }

    /// A payload read back. A row without the marker was written by a build that stored it in the clear: it is returned as
    /// it is, which is what keeps an existing queue sendable across the change.
    fn open_payload(&self, stored: &str) -> String {
        use kokogram_crypto::seal::OpenError;
        match kokogram_crypto::seal::open(&self.payload_key(), stored) {
            Ok(plain) => plain,
            Err(OpenError::WrongKey) => {
                // A database sealed under another key is not readable, and saying so is better than sending nothing at
                // all with no explanation.
                eprintln!("kokogram: a queued message could not be opened with this device's key");
                String::new()
            }
            Err(OpenError::Malformed) => String::new(),
        }
    }

    /// Seals every payload a previous build left in the clear, so the file stops holding message text after the first
    /// open. A row that cannot be read stays as it was: losing a queued message to a migration is worse than a plaintext
    /// row, and the read path still understands it.
    fn reseal_payloads(&self) {
        let c = self.c();
        let rows: Vec<(String, String, String)> = match c.prepare("SELECT client_id,content,payload FROM outbox WHERE payload<>'' AND payload NOT LIKE 'enc:v1:%'") {
            Ok(mut s) => s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|it| it.flatten().collect()).unwrap_or_default(),
            Err(_) => return,
        };
        let mut sealed_any = false;
        for (client_id, content, plain) in rows {
            let sealed = self.seal_payload(&plain);
            if !sealed.is_empty() {
                let _ = c.execute("UPDATE outbox SET payload=?, content=? WHERE client_id=?", params![sealed, self.seal_payload(&content), client_id]);
                sealed_any = true;
            }
        }
        if sealed_any {
            // An UPDATE does not erase what it replaced: SQLite leaves the old bytes in the page it wrote and marks the
            // room free, so the plaintext a person wrote can still be found in the file after the row no longer holds it.
            // The migration is the one moment the plaintext was guaranteed to be on disk, so the file is rewritten once,
            // here, rather than left to a later write that may never come.
            let _ = c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
            let _ = c.execute_batch("VACUUM");
            let _ = c.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
    }

    /// Takes the outbox away, for the test that a change which cannot be queued is not applied. A disk that cannot
    /// take the row is the case: the server being away is not a failure, it is the queue working.
    #[cfg(test)]
    pub(crate) fn break_outbox(&self) -> bool {
        self.c().execute("DROP TABLE outbox", []).is_ok()
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether this file's queue is sealed at rest. A fact read from the file, not an assumption: every row that has
    /// text carries the sealed form, and the record written when that was true is still there. A missing record counts as
    /// not sealed - "cannot confirm" is what a person needs to hear, and silence is only honest when the file says so.
    pub fn queue_sealed(&self) -> bool {
        self.kv_get(QUEUE_SEALED).as_deref() == Some("1") && self.plaintext_rows() == 0
    }

    /// Rows whose text is not in the sealed form. Both columns are sealed with the same key, so both are checked: a row
    /// written before the seal has the words in the clear in either. A query that fails counts as one row, because a file
    /// that cannot be read is not a file that can be vouched for.
    fn plaintext_rows(&self) -> usize {
        self.c()
            .query_row(
                "SELECT count(*) FROM outbox WHERE (payload<>'' AND payload NOT LIKE 'enc:v1:%') OR (content<>'' AND content NOT LIKE 'enc:v1:%')",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n as usize)
            .unwrap_or(1)
    }

    pub fn kv_get(&self, k: &str) -> Option<String> {
        self.c().query_row("SELECT v FROM kv WHERE k=?", [k], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn kv_set(&self, k: &str, v: &str) {
        let _ = self.c().execute("INSERT INTO kv VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=?2", [k, v]);
    }

    pub fn kv_delete(&self, k: &str) {
        let _ = self.c().execute("DELETE FROM kv WHERE k=?", [k]);
    }

    /// Stores a message. Returns its local id, or None when this author's client id is already in the chat.
    pub fn put_message(&self, m: &Message) -> Option<i64> {
        let c = self.c();
        let n = c
            .execute(
                "INSERT OR IGNORE INTO messages(chat_id,author,client_id,content,reply_to,created,edited,deleted) VALUES(?,?,?,?,?,?,?,0)",
                params![m.chat_id, m.author, m.client_id, m.content, m.reply_to, m.created, m.edited],
            )
            .ok()?;
        (n > 0).then(|| c.last_insert_rowid())
    }

    pub fn find(&self, chat_id: i64, author: &str, client_id: &str) -> Option<Message> {
        self.c().query_row(&format!("SELECT {COLS} FROM messages WHERE chat_id=? AND author=? AND client_id=?"), params![chat_id, author, client_id], row_msg).optional().ok().flatten()
    }

    pub fn get(&self, id: i64) -> Option<Message> {
        self.c().query_row(&format!("SELECT {COLS} FROM messages WHERE id=?"), [id], row_msg).optional().ok().flatten()
    }

    /// Replaces the text of a live message and stamps the edit time.
    pub fn set_content(&self, id: i64, content: &str, at: i64) {
        let _ = self.c().execute("UPDATE messages SET content=?, edited=? WHERE id=? AND deleted=0", params![content, at, id]);
    }

    pub fn mark_deleted(&self, id: i64) {
        let c = self.c();
        let _ = c.execute("UPDATE messages SET deleted=1, content='' WHERE id=?", [id]);
        let _ = c.execute("DELETE FROM pictures WHERE message_id=?", [id]);
    }

    pub fn picture_put(&self, message_id: i64, p: &Picture) {
        let _ = self.c().execute("INSERT OR REPLACE INTO pictures VALUES(?,?,?,?,?)", params![message_id, p.mime, p.w, p.h, p.bytes]);
    }

    pub fn picture_get(&self, message_id: i64) -> Option<Picture> {
        self.c().query_row("SELECT mime,w,h,data FROM pictures WHERE message_id=?", [message_id], |r| Ok(Picture { mime: r.get(0)?, w: r.get(1)?, h: r.get(2)?, bytes: r.get(3)? })).optional().ok().flatten()
    }

    /// Keeps `p` (or none, which takes the picture back) unless a newer one is already stored. True when it changed.
    pub fn avatar_put(&self, username: &str, p: Option<&Picture>, ts: i64) -> bool {
        let c = self.c();
        let newer = c.query_row("SELECT ts FROM avatars WHERE username=?", [username], |r| r.get::<_, i64>(0)).optional().ok().flatten().is_none_or(|old| ts >= old);
        if !newer {
            return false;
        }
        let _ = c.execute(
            "INSERT INTO avatars VALUES(?1,?2,?3,?4,?5,?6) ON CONFLICT(username) DO UPDATE SET ts=?2, mime=?3, w=?4, h=?5, data=?6",
            params![username, ts, p.map(|p| p.mime.as_str()), p.map(|p| p.w), p.map(|p| p.h), p.map(|p| p.bytes.as_slice())],
        );
        true
    }

    pub fn avatar_get(&self, username: &str) -> Option<Picture> {
        self.c()
            .query_row("SELECT mime,w,h,data FROM avatars WHERE username=?", [username], |r| {
                let mime: Option<String> = r.get(0)?;
                let data: Option<Vec<u8>> = r.get(3)?;
                Ok(mime.zip(data).map(|(mime, bytes)| Picture { mime, bytes, w: r.get(1).unwrap_or(0), h: r.get(2).unwrap_or(0) }))
            })
            .optional()
            .ok()
            .flatten()
            .flatten()
    }

    /// Keeps `name` (or none, which clears it) unless a newer one is already stored. True when it changed.
    pub fn name_put(&self, username: &str, name: Option<&str>, ts: i64) -> bool {
        let c = self.c();
        let newer = c.query_row("SELECT ts FROM names WHERE username=?", [username], |r| r.get::<_, i64>(0)).optional().ok().flatten().is_none_or(|old| ts >= old);
        if !newer {
            return false;
        }
        if name.is_none() {
            let _ = c.execute("DELETE FROM names WHERE username=?", [username]);
            return true;
        }
        let _ = c.execute(
            "INSERT INTO names VALUES(?1,?2,?3) ON CONFLICT(username) DO UPDATE SET ts=?2, name=?3",
            params![username, ts, name],
        );
        true
    }

    pub fn name_get(&self, username: &str) -> Option<String> {
        self.c().query_row("SELECT name FROM names WHERE username=?", [username], |r| r.get::<_, Option<String>>(0)).optional().ok().flatten().flatten()
    }

    /// Newest `limit` messages older than `before`, returned oldest first.
    pub fn messages(&self, chat: i64, before: Option<i64>, limit: usize) -> Vec<Message> {
        let c = self.c();
        let Ok(mut s) = c.prepare(&format!("SELECT {COLS} FROM messages WHERE chat_id=? AND id<? ORDER BY id DESC LIMIT ?")) else { return vec![] };
        let mut v: Vec<Message> = s.query_map(params![chat, before.unwrap_or(i64::MAX), limit as i64], row_msg).map(|it| it.flatten().collect()).unwrap_or_default();
        v.reverse();
        v
    }

    pub fn newest_id(&self, chat: i64) -> i64 {
        self.c().query_row("SELECT COALESCE(MAX(id),0) FROM messages WHERE chat_id=?", [chat], |r| r.get(0)).unwrap_or(0)
    }

    /// Records how far `user` has read in `chat`, never moving back. Returns true when it moved.
    pub fn set_peer_read(&self, chat_id: i64, user: &str, id: i64) -> bool {
        self.c().execute("INSERT INTO peer_reads VALUES(?1,?2,?3) ON CONFLICT(chat_id,username) DO UPDATE SET upto=?3 WHERE ?3>upto", params![chat_id, user, id]).map(|n| n > 0).unwrap_or(false)
    }

    /// The newest message in `chat` that `user` has read, as this device numbers them.
    pub fn peer_read(&self, chat_id: i64, user: &str) -> Option<i64> {
        self.c().query_row("SELECT upto FROM peer_reads WHERE chat_id=? AND username=?", params![chat_id, user], |r| r.get(0)).ok()
    }

    /// Moves the read marker forward, never back. Returns true when it moved.
    pub fn set_read_upto(&self, chat_id: i64, id: i64) -> bool {
        self.c().execute("INSERT INTO reads VALUES(?1,?2) ON CONFLICT(chat_id) DO UPDATE SET upto=?2 WHERE ?2>upto", params![chat_id, id]).map(|n| n > 0).unwrap_or(false)
    }

    /// Messages from other people in `chat_id` that arrived after the read marker.
    pub fn unread(&self, chat_id: i64, me: &str) -> i64 {
        self.c()
            .query_row("SELECT COUNT(*) FROM messages WHERE chat_id=?1 AND author<>?2 AND deleted=0 AND id>COALESCE((SELECT upto FROM reads WHERE chat_id=?1),0)", params![chat_id, me], |r| r.get(0))
            .unwrap_or(0)
    }

    /// Empties the store for a new account or a sign-out.
    ///
    /// The queue-seal record is written back here for the same reason the open writes it: a wiped file holds no queued
    /// text, and leaving the record absent made every fresh sign-up meet the unsealed-queue notice - the line fired on the
    /// chat list of an account that had never queued anything, which is exactly the cry-wolf the line exists to avoid.
    /// The vacuum is the open's rule as well: a deleted row leaves its words in a free page, where no query finds them and
    /// grep does.
    pub fn clear_all(&self) {
        let _ = self.c().execute_batch("DELETE FROM messages; DELETE FROM pictures; DELETE FROM avatars; DELETE FROM names; DELETE FROM outbox; DELETE FROM kv; DELETE FROM sessions; DELETE FROM pins; DELETE FROM reads; DELETE FROM processed; DELETE FROM group_out; DELETE FROM group_shared; DELETE FROM group_in;");
        let _ = self.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        let _ = self.c().execute_batch("VACUUM");
        let _ = self.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        if self.plaintext_rows() == 0 {
            self.kv_set(QUEUE_SEALED, "1");
        }
    }

    /// A new login is a new server device: its own identity, no sessions, no device id yet.
    pub fn reset_device(&self) {
        let c = self.c();
        let _ = c.execute_batch("DELETE FROM sessions; DELETE FROM group_out; DELETE FROM group_shared; DELETE FROM group_in; DELETE FROM kv WHERE k IN ('identity','published','device_id');");
    }

    /// True when the row is in the outbox afterwards. A failed insert says so instead of looking like a send.
    pub fn outbox_add(&self, o: &OutRow) -> bool {
        match self.c().execute(
            // Columns named rather than positional: a column added since (the failed flag) would otherwise shift every
            // value by one and the insert would fail silently behind `OR IGNORE`.
            "INSERT OR IGNORE INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created,prep) VALUES(?,?,?,?,?,?,NULL,strftime('%s','now'),'queued')",
            // The row keeps two copies of the words - `content` for the screen and `payload` for the send - and both go to
            // disk sealed. Sealing only the payload left the message readable in the content column, which the frame of a
            // test caught: the file still held the text.
            params![o.client_id, o.chat_id, o.kind, self.seal_payload(&o.content), o.reply_to, self.seal_payload(&o.payload)],
        ) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("kokogram: outbox insert failed for {}: {e}", o.client_id);
                false
            }
        }
    }

    pub fn outbox_prepared(&self, client_id: &str, envelopes: &str) {
        // The envelopes and the fact that this file holds them are one write: a row that has them and does not say so is
        // the state the screen cannot describe.
        let _ = self.c().execute("UPDATE outbox SET prepared=?, prep='prepared' WHERE client_id=?", params![envelopes, client_id]);
    }

    /// Says the flush is about to prepare this row and that this file has not recorded a preparation.
    ///
    /// Written before the attempt rather than after it, because the failure this state exists for is the write after the
    /// attempt: a row prepared in memory whose envelopes cannot be written keeps this value, which is the truth the screen
    /// needs - this device cannot keep the fact. A row that already says 'prepared' keeps saying it, so a resend of an
    /// already-sealed row never walks backwards.
    pub fn outbox_trying(&self, client_id: &str) {
        let _ = self.c().execute("UPDATE outbox SET prep='unprepared' WHERE client_id=? AND prep IN ('unknown','queued')", [client_id]);
    }

    pub fn outbox_get(&self, client_id: &str) -> Option<OutRow> {
        self.outbox_rows("WHERE client_id=?1", &client_id).into_iter().next()
    }

    /// The profile picture sends still waiting for a chat.
    pub fn outbox_avatars(&self, chat_id: i64) -> Vec<OutRow> {
        self.outbox_rows("WHERE kind='avatar' AND chat_id=?1", &chat_id)
    }

    /// The display name sends still waiting for a chat.
    pub fn outbox_names(&self, chat_id: i64) -> Vec<OutRow> {
        self.outbox_rows("WHERE kind='name' AND chat_id=?1", &chat_id)
    }

    /// The rows waiting to go out for one chat of one kind, oldest first.
    pub fn outbox_kind(&self, chat_id: i64, kind: &str) -> Vec<OutRow> {
        let c = self.c();
        let Ok(mut s) = c.prepare("SELECT client_id,chat_id,kind,content,reply_to,payload,prepared FROM outbox WHERE kind=?2 AND chat_id=?1 ORDER BY created, rowid") else { return vec![] };
        let rows: Vec<OutRow> = s
            .query_map(rusqlite::params![chat_id, kind], |r| Ok(OutRow { client_id: r.get(0)?, chat_id: r.get(1)?, kind: r.get(2)?, content: r.get(3)?, reply_to: r.get(4)?, payload: r.get(5)?, prepared: r.get(6)? }))
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        rows.into_iter().map(|mut o| { o.content = self.open_payload(&o.content); o.payload = self.open_payload(&o.payload); o }).collect()
    }

    pub fn outbox_remove(&self, client_id: &str) -> bool {
        self.c().execute("DELETE FROM outbox WHERE client_id=?", [client_id]).map(|n| n > 0).unwrap_or(false)
    }

    fn outbox_rows(&self, filter: &str, arg: &dyn rusqlite::ToSql) -> Vec<OutRow> {
        let c = self.c();
        let sql = format!("SELECT client_id,chat_id,kind,content,reply_to,payload,prepared FROM outbox {filter} ORDER BY created, rowid");
        let Ok(mut s) = c.prepare(&sql) else { return vec![] };
        let out: Vec<OutRow> = s
            .query_map([arg], |r| {
                let payload: String = r.get(5)?;
                Ok(OutRow { client_id: r.get(0)?, chat_id: r.get(1)?, kind: r.get(2)?, content: r.get(3)?, reply_to: r.get(4)?, payload, prepared: r.get(6)? })
            })
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        // Sealed on the way out, in one place, so every reader gets the payload rather than the ciphertext.
        let out = out.into_iter().map(|mut o| { o.content = self.open_payload(&o.content); o.payload = self.open_payload(&o.payload); o }).collect();
        out
    }

    /// Everything waiting to go out, oldest first.
    /// Everything that should go out, oldest first. A refused row is not here: retrying it on its own is not a fix, and
    /// a person who wants to try again puts it back with `outbox_retry`.
    pub fn outbox_all(&self) -> Vec<OutRow> {
        self.outbox_rows("WHERE failed=0 AND ?1 IS NULL", &Option::<i64>::None)
    }

    /// The messages the UI shows as sending, in one chat or all of them.
    pub fn outbox(&self, chat: Option<i64>) -> Vec<OutboxItem> {
        let c = self.c();
        let Ok(mut s) = c.prepare("SELECT client_id,chat_id,content,reply_to,failed,prep FROM outbox WHERE kind='msg' AND (?1 IS NULL OR chat_id=?1) ORDER BY created, rowid") else { return vec![] };
        let arg = chat;
        let rows: Vec<OutboxItem> = s
            .query_map([&arg as &dyn rusqlite::ToSql], |r| Ok(OutboxItem { client_id: r.get(0)?, chat_id: r.get(1)?, content: r.get(2)?, reply_to: r.get(3)?, failed: r.get::<_, i64>(4)? != 0, prep: r.get::<_, Option<String>>(5)?.unwrap_or_else(|| "unknown".into()) }))
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        rows.into_iter().map(|mut o| { o.content = self.open_payload(&o.content); o }).collect()
    }

    /// Says why a row is waiting for something that is not the network. The row stays queued and the flush keeps trying
    /// it, so the wait ends by itself the moment the reason does.
    pub fn outbox_wait(&self, client_id: &str, reason: &str) {
        // The same reason twice is the same row. A waiting message is retried on every pass, so an unconditional write here
        // touched a record that had not changed once per pass for as long as the wait lasted.
        let _ = self.c().execute(
            "UPDATE outbox SET waiting=? WHERE client_id=? AND (waiting IS NULL OR waiting<>?)",
            params![reason, client_id, reason],
        );
    }

    /// The rows that are waiting, with the reason, for one chat or all of them.
    pub fn outbox_waiting(&self, chat: Option<i64>) -> Vec<(String, String)> {
        let c = self.c();
        let Ok(mut s) = c.prepare("SELECT client_id,waiting FROM outbox WHERE kind='msg' AND waiting IS NOT NULL AND (?1 IS NULL OR chat_id=?1)") else { return vec![] };
        s.query_map([&chat as &dyn rusqlite::ToSql], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|it| it.flatten().collect())
            .unwrap_or_default()
    }

    /// Marks a row the server refused. It stays in the outbox so the screen can show it, and the flush skips it.
    pub fn outbox_fail(&self, client_id: &str) {
        let _ = self.c().execute("UPDATE outbox SET failed=1 WHERE client_id=?", [client_id]);
    }

    /// The chat a row belongs to, for an event that has to name it.
    pub fn outbox_chat(&self, client_id: &str) -> Option<i64> {
        self.c().query_row("SELECT chat_id FROM outbox WHERE client_id=?", [client_id], |r| r.get(0)).ok()
    }

    /// Puts a refused row back in the queue, for a person who wants to try again.
    pub fn outbox_retry(&self, client_id: &str) -> bool {
        self.c().execute("UPDATE outbox SET failed=0 WHERE client_id=? AND failed=1", [client_id]).map(|n| n > 0).unwrap_or(false)
    }

    pub fn session_get(&self, user: &str, device: i64) -> Option<(String, String)> {
        self.c().query_row("SELECT identity,pickle FROM sessions WHERE username=? AND device=?", params![user, device], |r| Ok((r.get(0)?, r.get(1)?))).optional().ok().flatten()
    }

    pub fn session_put(&self, user: &str, device: i64, identity: &str, pickle: &str) {
        let _ = self.c().execute("INSERT INTO sessions VALUES(?1,?2,?3,?4) ON CONFLICT(username,device) DO UPDATE SET identity=?3, pickle=?4", params![user, device, identity, pickle]);
    }

    pub fn session_drop(&self, user: &str, device: i64) {
        let _ = self.c().execute("DELETE FROM sessions WHERE username=? AND device=?", params![user, device]);
    }

    pub fn pin_get(&self, user: &str, device: i64) -> Option<String> {
        self.c().query_row("SELECT identity FROM pins WHERE username=? AND device=?", params![user, device], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn pin_put(&self, user: &str, device: i64, identity: &str) {
        let _ = self.c().execute("INSERT OR REPLACE INTO pins VALUES(?,?,?)", params![user, device, identity]);
    }

    pub fn pins_of(&self, user: &str) -> Vec<(i64, String)> {
        let c = self.c();
        let Ok(mut s) = c.prepare("SELECT device,identity FROM pins WHERE username=? ORDER BY device") else { return vec![] };
        s.query_map([user], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    /// Forgets what we pinned and every session with this user, so the next send starts fresh.
    pub fn forget_peer(&self, user: &str) {
        let c = self.c();
        let _ = c.execute("DELETE FROM pins WHERE username=?", [user]);
        let _ = c.execute("DELETE FROM sessions WHERE username=?", [user]);
        let _ = c.execute("DELETE FROM group_in WHERE username=?", [user]);
        let _ = c.execute("DELETE FROM group_shared WHERE username=?", [user]);
    }

    pub fn group_out_get(&self, chat: i64) -> Option<String> {
        self.c().query_row("SELECT pickle FROM group_out WHERE chat_id=?", [chat], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn group_out_put(&self, chat: i64, pickle: &str) {
        let _ = self.c().execute("INSERT INTO group_out VALUES(?1,?2) ON CONFLICT(chat_id) DO UPDATE SET pickle=?2", params![chat, pickle]);
    }

    /// Starts a new sending session: the old one and who held its key are forgotten.
    pub fn group_out_reset(&self, chat: i64) {
        let c = self.c();
        let _ = c.execute("DELETE FROM group_out WHERE chat_id=?", [chat]);
        let _ = c.execute("DELETE FROM group_shared WHERE chat_id=?", [chat]);
    }

    pub fn group_shared_add(&self, chat: i64, user: &str, device: i64, session: &str) {
        let _ = self.c().execute("INSERT OR IGNORE INTO group_shared VALUES(?,?,?,?)", params![chat, user, device, session]);
    }

    /// Every device that holds the key of `session`.
    pub fn group_shared_of(&self, chat: i64, session: &str) -> Vec<(String, i64)> {
        let c = self.c();
        let Ok(mut s) = c.prepare("SELECT username,device FROM group_shared WHERE chat_id=? AND session_id=?") else { return vec![] };
        s.query_map(params![chat, session], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    pub fn group_in_get(&self, chat: i64, user: &str, device: i64, session: &str) -> Option<String> {
        self.c().query_row("SELECT pickle FROM group_in WHERE chat_id=? AND username=? AND device=? AND session_id=?", params![chat, user, device, session], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn group_in_put(&self, chat: i64, user: &str, device: i64, session: &str, pickle: &str) {
        let _ = self.c().execute("INSERT INTO group_in VALUES(?1,?2,?3,?4,?5) ON CONFLICT(chat_id,username,device,session_id) DO UPDATE SET pickle=?5", params![chat, user, device, session, pickle]);
    }

    pub fn is_processed(&self, id: i64) -> bool {
        self.c().query_row("SELECT 1 FROM processed WHERE id=?", [id], |_| Ok(())).optional().ok().flatten().is_some()
    }

    /// Remembers a mailbox id so a redelivery after a crash is acked instead of decrypted twice.
    pub fn mark_processed(&self, id: i64) {
        let c = self.c();
        let _ = c.execute("INSERT OR IGNORE INTO processed VALUES(?)", [id]);
        let _ = c.execute("DELETE FROM processed WHERE id<?", [id - 2000]);
    }

    /// Full-text search over cached messages. `chats` limits the scope; empty means every chat.
    pub fn search(&self, query: &str, chats: &[i64], limit: usize) -> Vec<Message> {
        let Some(q) = fts_query(query) else { return vec![] };
        let ids = chats.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",");
        let scope = if chats.is_empty() { String::new() } else { format!("AND m.chat_id IN ({ids})") };
        let c = self.c();
        let sql = format!("SELECT {} FROM msg_fts f JOIN messages m ON m.id=f.rowid WHERE msg_fts MATCH ?1 AND m.deleted=0 {scope} ORDER BY m.id DESC LIMIT ?2", COLS.split(',').map(|x| format!("m.{x}")).collect::<Vec<_>>().join(","));
        let Ok(mut s) = c.prepare(&sql) else { return vec![] };
        s.query_map(params![q, limit as i64], row_msg).map(|it| it.flatten().collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queued(client_id: &str, text: &str) -> OutRow {
        OutRow { client_id: client_id.into(), chat_id: 1, kind: "msg".into(), content: text.into(), reply_to: None, payload: format!("{{\"id\":\"{client_id}\",\"text\":\"{text}\"}}"), prepared: None }
    }

    fn holds(bytes: &[u8], needle: &[u8]) -> bool {
        bytes.windows(needle.len()).any(|w| w == needle)
    }

    /// The states a queued row can report about whether this file recorded a preparation.
    ///
    /// The last assertion is the one worth keeping: a row written before the column existed must not be given a state it
    /// never had. "Unknown" draws as the app always drew, and the row becomes real the next time it is written.
    #[test]
    fn a_row_says_whether_this_file_recorded_a_preparation() {
        let dir = std::env::temp_dir().join(format!("koko-prep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        let c = Cache::open_with_key(path, [9u8; 32]).unwrap();
        // A row this build enqueued claims nothing: the flush has not tried it, so nothing has failed.
        assert!(c.outbox_add(&queued("p1", "hello")));
        assert_eq!(c.outbox(None)[0].prep, "queued");
        // The flush is about to try it, and this file has not recorded a preparation.
        c.outbox_trying("p1");
        assert_eq!(c.outbox(None)[0].prep, "unprepared");
        // Once the envelopes are here, a later pass does not walk the row backwards.
        c.outbox_prepared("p1", "[]");
        assert_eq!(c.outbox(None)[0].prep, "prepared");
        c.outbox_trying("p1");
        assert_eq!(c.outbox(None)[0].prep, "prepared", "a row whose envelopes are in the file keeps saying so");
        // A row written by a build that did not have the column.
        c.c().execute("INSERT INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) VALUES('old',1,'msg','x',NULL,'y',NULL,0)", []).unwrap();
        let old = c.outbox(None).into_iter().find(|o| o.client_id == "old").unwrap();
        assert_eq!(old.prep, "unknown", "a row from an older file is not given a state it never had");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The downgrade path: a file this build wrote, read by a client that predates the preparation column.
    ///
    /// A schema change that only new clients understand is a downgrade path, and people have one: a phone that has not
    /// updated, or a build someone rolls back to. The statements below are the previous release's, quoted from
    /// `v0.12.61:kokogram-client-core/src/cache.rs` - the insert that names its columns and the select the screen reads - and
    /// the answer this test exists to keep is "the old client ignores the column and draws as before", not "it fails".
    #[test]
    fn a_file_written_now_is_read_by_a_client_that_never_heard_of_the_preparation_state() {
        let dir = std::env::temp_dir().join(format!("koko-down-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        {
            // This build writes a row and marks it unprepared.
            let c = Cache::open_with_key(path, [11u8; 32]).unwrap();
            assert!(c.outbox_add(&queued("now", "written by this build")));
            c.outbox_trying("now");
            assert_eq!(c.outbox(None)[0].prep, "unprepared");
        }
        // Now the old client: its own statements, against the same file, with no knowledge of `prep`.
        let db = rusqlite::Connection::open(path).unwrap();
        let mut select = db
            .prepare("SELECT client_id,chat_id,content,reply_to,failed FROM outbox WHERE kind='msg' AND (?1 IS NULL OR chat_id=?1) ORDER BY created, rowid")
            .expect("the previous release's select must still run against a file this build wrote");
        let rows: Vec<(String, i64, String, Option<i64>, i64)> = select
            .query_map([Option::<i64>::None], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
            .unwrap()
            .map(|it| it.unwrap())
            .collect();
        assert_eq!(rows.len(), 1, "the old client still sees the queued row");
        assert_eq!(rows[0].0, "now");
        drop(select);
        // And an old client's insert lands: the column it has never heard of takes its default rather than failing.
        db.execute(
            "INSERT OR IGNORE INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) VALUES(?1,?2,?3,?4,?5,?6,NULL,strftime('%s','now'))",
            rusqlite::params!["old", 1i64, "msg", "written by an older build", Option::<i64>::None, "p"],
        )
        .expect("the previous release's insert must still work");
        drop(db);
        // And this build reads that row back as unknown, which draws exactly as the old client drew it.
        let again = Cache::open_with_key(path, [11u8; 32]).unwrap();
        let old = again.outbox(None).into_iter().find(|o| o.client_id == "old").expect("the old client's row is here");
        assert_eq!(old.prep, "unknown", "a row from an older client is not given a state it never had");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same reason twice is the same row: a waiting message is retried on every pass, and a write per pass is a write for
    /// a record that has not changed.
    #[test]
    fn a_waiting_row_is_only_written_when_the_reason_changes() {
        let dir = std::env::temp_dir().join(format!("koko-wait-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        let c = Cache::open_with_key(path, [13u8; 32]).unwrap();
        assert!(c.outbox_add(&queued("w1", "hello")));
        c.outbox_wait("w1", "this will go when alice opens Kokogram on a device");
        let before: i64 = c.c().query_row("SELECT changes()", [], |r| r.get(0)).unwrap();
        assert_eq!(before, 1, "the first reason is written");
        c.outbox_wait("w1", "this will go when alice opens Kokogram on a device");
        let again: i64 = c.c().query_row("SELECT changes()", [], |r| r.get(0)).unwrap();
        assert_eq!(again, 0, "the same reason again changes nothing");
        c.outbox_wait("w1", "this will go when bob opens Kokogram on a device");
        let changed: i64 = c.c().query_row("SELECT changes()", [], |r| r.get(0)).unwrap();
        assert_eq!(changed, 1, "a different reason is a change and is written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_queued_message_is_not_readable_in_the_database_file() {
        let dir = std::env::temp_dir().join(format!("koko-seal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        {
            let c = Cache::open_with_key(path, [7u8; 32]).unwrap();
            assert!(c.outbox_add(&queued("m1", "the words nobody should read")));
            // What a reader gets is the payload itself, not the ciphertext: the seal is the disk's business.
            let back = c.outbox_get("m1").unwrap().payload;
            assert!(back.contains("the words nobody should read"), "a queued payload reads back as it went in: {back}");
            let _ = c.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
        let bytes = std::fs::read(path).unwrap();
        assert!(!holds(&bytes, b"nobody should read"), "the database file must not hold the text of a message that has not been sent");
        // And a fresh open with the same key still has it, so the seal is not a way to lose the queue.
        let again = Cache::open_with_key(path, [7u8; 32]).unwrap();
        assert!(again.outbox_get("m1").unwrap().payload.contains("the words nobody should read"), "a queued message survives a restart");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two things in this test are load-bearing and neither is obvious from reading it:
    ///
    /// The fixture is long on purpose. A short row is overwritten in place when it is re-sealed, so a test written with one
    /// passes whether or not the file is ever rewritten and proves nothing about free pages. The payload here fills pages
    /// of its own, which is what makes the re-seal free the page the plaintext was on.
    ///
    /// The compaction in `reseal_payloads` is what makes the last assertion true. With the VACUUM disabled this test fails
    /// at "after the first open the file no longer holds it either" - checked by doing it - so if that line is ever removed
    /// for being slow, this test is the thing that will say so.
    #[test]
    fn a_database_written_before_the_change_keeps_its_queued_messages() {
        let dir = std::env::temp_dir().join(format!("koko-migrate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        // What the build before this one left behind: the payload in the clear, in a database with the same schema.
        {
            let c = Cache::open(path).unwrap();
            // Long enough to fill pages of its own, so the re-seal frees the page the plaintext was on instead of
            // overwriting it in place. A short row would let this pass whether or not the file is rewritten.
            let long = format!("the old words {}", "and more of them ".repeat(300));
            c.c().execute(
                "INSERT INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) VALUES('old','1','msg',?1,NULL,?2,NULL,1)",
                rusqlite::params![long, format!("{{\"text\":\"{long}\"}}")],
            ).unwrap();
            let _ = c.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
        assert!(holds(&std::fs::read(path).unwrap(), b"the old words"), "the fixture has to start as the old build left it, or this proves nothing");
        // Opening it with a key seals what was there, and the message is still the same message.
        let c = Cache::open_with_key(path, [9u8; 32]).unwrap();
        let row = c.outbox_get("old").expect("a queued message written by the old build must still be there");
        assert!(row.payload.contains("the old words"), "and it has to be the same words, or it cannot be sent: {}", row.payload);
        assert!(row.content.starts_with("the old words"), "the display copy has to survive the migration too: {}", &row.content[..40.min(row.content.len())]);
        let _ = c.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        drop(c);
        assert!(!holds(&std::fs::read(path).unwrap(), b"the old words"), "after the first open the file no longer holds it either");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A wiped store is a store with no queue in it, and a screen must not be told otherwise.
    ///
    /// Every fresh sign-up wiped the file and left the seal record absent, so the chat list met the unsealed-queue notice on
    /// an account that had never queued anything. The scene found it: two tests failed with the notice already on screen
    /// before they had done anything.
    #[test]
    fn a_wiped_store_says_its_queue_is_sealed() {
        let dir = std::env::temp_dir().join(format!("koko-wiped-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);

        let c = Cache::open_with_key(path, [9u8; 32]).unwrap();
        // A queued row in the clear, as a device coming from a build before the seal would have.
        c.c().execute(
            "INSERT INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) VALUES('old','1','msg','in the clear',NULL,'{\"text\":\"in the clear\"}',NULL,1)",
            [],
        ).unwrap();
        assert!(!c.queue_sealed(), "a row in the clear is not a sealed queue");

        c.clear_all();
        assert!(c.queue_sealed(), "a wiped store holds no queued text, so it must not make a screen warn about it");
        assert_eq!(c.plaintext_rows(), 0, "and the scan has to agree with the record");
    }

    /// The question a screen asks before it says anything about the queue. Three states, and the middle one is the one
    /// that matters: a file with text in the clear answers "not sealed" even though a record says it once was, because
    /// the record is a note about the file and the file is the thing the person is exposed by.
    #[test]
    fn the_queue_can_say_whether_it_is_sealed_and_says_no_when_it_cannot_tell() {
        let dir = std::env::temp_dir().join(format!("koko-sealed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);

        // A file this build made: sealed, and it says so.
        let c = Cache::open_with_key(path, [3u8; 32]).unwrap();
        assert!(c.queue_sealed(), "a fresh file has no unsealed text in it and must say so");

        // A row that got into the file without the seal, which is what a failed migration leaves behind: the record is
        // still there from the open, and the answer has to be no anyway.
        c.c().execute(
            "INSERT INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) VALUES('raw','1','msg','in the clear',NULL,'{\"text\":\"in the clear\"}',NULL,1)",
            [],
        ).unwrap();
        assert!(!c.queue_sealed(), "a file holding text in the clear must never answer that it is sealed");
        drop(c);

        // Opening it again is the migration: the row is sealed, and the answer goes back to yes.
        let again = Cache::open_with_key(path, [3u8; 32]).unwrap();
        assert!(again.queue_sealed(), "the open seals what was there, so the next answer is yes");
        let row = again.outbox_get("raw").expect("the row survives the migration");
        assert!(row.content.starts_with("in the clear"), "and it is the same message: {}", row.content);
        let _ = again.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        drop(again);
        assert!(!holds(&std::fs::read(path).unwrap(), b"in the clear"), "and the file itself no longer holds the words");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The case that produced this: a row that was never sealed and then deleted. No query can find it, the record can
    /// say sealed, and the words are still in a free page until the file is rewritten. The assertion is on the bytes of
    /// the file, because that is where the exposure is - a query would pass on the broken version.
    #[test]
    fn a_file_that_could_not_seal_is_rewritten_before_it_claims_to_be_sealed() {
        let dir = std::env::temp_dir().join(format!("koko-unsealed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        {
            let c = Cache::open_with_key(path, [11u8; 32]).unwrap();
            let long = format!("the words that never got sealed {}", "and more of them ".repeat(200));
            c.c().execute(
                "INSERT INTO outbox(client_id,chat_id,kind,content,reply_to,payload,prepared,created) VALUES('never','1','msg',?1,NULL,?2,NULL,1)",
                rusqlite::params![long, format!("{{\"text\":\"{long}\"}}")],
            ).unwrap();
            // The disk refuses the rewrite, which is how a queue ends up unsealed with no record: the migration ran and
            // could not do its work.
            c.c().execute("CREATE TRIGGER seal_refused BEFORE UPDATE ON outbox BEGIN SELECT RAISE(ABORT,'refused'); END", []).unwrap();
            c.kv_delete(QUEUE_SEALED);
            let _ = c.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
        assert!(holds(&std::fs::read(path).unwrap(), b"the words that never got sealed"), "the fixture has to start with the words in the file");
        // The row goes away without ever being sealed, exactly as a message that finally sent would.
        {
            let c = Cache::open_with_key(path, [11u8; 32]).unwrap();
            c.c().execute("DROP TRIGGER seal_refused", []).unwrap();
            c.c().execute("DELETE FROM outbox WHERE client_id='never'", []).unwrap();
            let _ = c.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        }
        assert!(holds(&std::fs::read(path).unwrap(), b"the words that never got sealed"), "a delete leaves the words in a free page: this is the state the notice is for");
        // Now the open: no record, so the file is rewritten before anything may call it sealed.
        let c = Cache::open_with_key(path, [11u8; 32]).unwrap();
        assert!(c.queue_sealed(), "with nothing left in the table and the file rewritten, it is sealed");
        let _ = c.c().execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
        drop(c);
        assert!(!holds(&std::fs::read(path).unwrap(), b"the words that never got sealed"), "the file must not hold the words after it says it is sealed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_whose_record_is_missing_answers_no() {
        let dir = std::env::temp_dir().join(format!("koko-norecord-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let path = path.to_str().unwrap();
        let _ = std::fs::remove_file(path);
        let c = Cache::open_with_key(path, [5u8; 32]).unwrap();
        assert!(c.queue_sealed());
        // What an older build leaves: the text may be sealed, but nothing recorded that anyone checked. Silence here
        // would be a claim the file cannot back up.
        c.kv_delete(QUEUE_SEALED);
        assert!(!c.queue_sealed(), "no record is not the same as sealed");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_database_is_owner_only_because_the_queue_holds_plain_text() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let dir = std::env::temp_dir().join(format!("koko-perm-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("cache.db");
            let path = path.to_str().unwrap();
            let _ = std::fs::remove_file(path);
            // A database left at 0644 by an older build is corrected rather than left as it was.
            std::fs::write(path, b"").unwrap();
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o644)).unwrap();
            let _c = super::Cache::open(path).unwrap();
            let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "queued message text is in the clear, so only its owner may read the database (mode was {mode:o})");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    fn m(ch: i64, author: &str, cid: &str, text: &str) -> Message {
        Message { id: 0, chat_id: ch, author: author.into(), client_id: cid.into(), content: text.into(), reply_to: None, created: 1, edited: None, deleted: false }
    }

    fn encoded(format: image::ImageFormat) -> String {
        use base64::Engine as _;
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(2, 3, image::Rgba([10, 20, 30, 255])));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, format).unwrap();
        base64::engine::general_purpose::STANDARD.encode(out.into_inner())
    }

    fn wire(mime: &str, data: &str) -> crate::e2e::Image {
        crate::e2e::Image { mime: mime.into(), data: data.into(), w: 2, h: 3 }
    }

    #[test]
    fn a_picture_decodes_and_belongs_to_its_message_until_it_is_deleted() {
        let c = Cache::open(":memory:").unwrap();
        let id = c.put_message(&m(1, "a", "c1", "look")).unwrap();
        let p = Picture::from_wire(wire("image/png", &encoded(image::ImageFormat::Png))).unwrap();
        assert_eq!((p.w, p.h), (2, 3));
        assert!(!p.bytes.is_empty());
        c.picture_put(id, &p);
        assert_eq!(c.picture_get(id), Some(p));
        c.mark_deleted(id);
        assert_eq!(c.picture_get(id), None);
    }

    #[test]
    fn a_picture_we_cannot_draw_is_dropped() {
        assert!(Picture::from_wire(wire("image/svg+xml", "AQID")).is_none());
        assert!(Picture::from_wire(wire("image/png", "not base64!")).is_none());
        assert!(Picture::from_wire(wire("image/png", "")).is_none());
    }

    #[test]
    fn the_newest_profile_picture_wins_and_can_be_taken_back() {
        let c = Cache::open(":memory:").unwrap();
        let p = Picture::from_wire(wire("image/webp", &encoded(image::ImageFormat::WebP))).unwrap();
        assert!(c.avatar_put("bob", Some(&p), 10));
        assert_eq!(c.avatar_get("bob"), Some(p.clone()));
        assert!(!c.avatar_put("bob", None, 5), "an older update is ignored");
        assert_eq!(c.avatar_get("bob"), Some(p));
        assert!(c.avatar_put("bob", None, 11));
        assert_eq!(c.avatar_get("bob"), None);
        assert_eq!(c.avatar_get("nobody"), None);

        assert!(c.name_put("bob", Some("Bob"), 10));
        assert_eq!(c.name_get("bob").as_deref(), Some("Bob"));
        assert!(!c.name_put("bob", Some("Older"), 5), "an older name is ignored");
        assert_eq!(c.name_get("bob").as_deref(), Some("Bob"));
        assert!(c.name_put("bob", None, 11));
        assert_eq!(c.name_get("bob"), None);
        assert_eq!(c.name_get("nobody"), None);
    }

    #[test]
    fn image_dimensions_come_from_the_file_not_the_payload() {
        let mut image = wire("image/png", &encoded(image::ImageFormat::Png));
        image.w = 65_535;
        image.h = 65_535;
        let p = Picture::from_wire(image).unwrap();
        assert_eq!((p.w, p.h), (2, 3));
    }

    #[test]
    fn pages_newest_first_in_order() {
        let c = Cache::open(":memory:").unwrap();
        for i in 1..=10 {
            c.put_message(&m(1, "a", &format!("c{i}"), "x")).unwrap();
        }
        c.put_message(&m(2, "a", "o", "other")).unwrap();
        let page = c.messages(1, None, 4);
        assert_eq!(page.iter().map(|x| x.id).collect::<Vec<_>>(), [7, 8, 9, 10]);
        let older = c.messages(1, Some(7), 4);
        assert_eq!(older.iter().map(|x| x.id).collect::<Vec<_>>(), [3, 4, 5, 6]);
        assert_eq!(c.newest_id(1), 10);
    }

    #[test]
    fn a_client_id_is_stored_once_per_author_and_chat() {
        let c = Cache::open(":memory:").unwrap();
        assert!(c.put_message(&m(1, "a", "x", "one")).is_some());
        assert!(c.put_message(&m(1, "a", "x", "again")).is_none(), "a redelivery changes nothing");
        assert!(c.put_message(&m(1, "b", "x", "same id, other author")).is_some());
        assert_eq!(c.find(1, "a", "x").unwrap().content, "one");
    }

    #[test]
    fn edits_and_deletes_apply_and_fts_follows() {
        let c = Cache::open(":memory:").unwrap();
        let id = c.put_message(&m(1, "a", "x", "hello world")).unwrap();
        assert_eq!(c.search("hello", &[], 10).len(), 1);
        c.set_content(id, "goodbye world", 5);
        assert!(c.search("hello", &[], 10).is_empty());
        assert_eq!(c.search("goodb", &[], 10).len(), 1, "prefix match on the last word");
        assert_eq!(c.get(id).unwrap().edited, Some(5));
        c.mark_deleted(id);
        assert!(c.search("goodbye", &[], 10).is_empty());
        c.set_content(id, "back from the dead", 6);
        assert_eq!(c.get(id).unwrap().content, "", "a deleted message cannot be edited");
    }

    #[test]
    fn search_scope_and_hostile_input() {
        let c = Cache::open(":memory:").unwrap();
        c.put_message(&m(1, "a", "1", "alpha beta")).unwrap();
        let two = c.put_message(&m(2, "a", "2", "alpha gamma")).unwrap();
        assert_eq!(c.search("alpha", &[], 10).len(), 2);
        assert_eq!(c.search("alpha", &[2], 10).iter().map(|x| x.id).collect::<Vec<_>>(), [two]);
        assert!(c.search("\"unbalanced AND (", &[], 10).is_empty());
        assert!(c.search("   ", &[], 10).is_empty());
    }

    #[test]
    fn a_peer_read_marker_only_moves_forward() {
        let c = Cache::open(":memory:").unwrap();
        let a = c.put_message(&m(1, "me", "1", "one")).unwrap();
        let b = c.put_message(&m(1, "me", "2", "two")).unwrap();
        assert_eq!(c.peer_read(1, "bob"), None, "nothing read yet");
        assert!(c.set_peer_read(1, "bob", b));
        assert_eq!(c.peer_read(1, "bob"), Some(b));
        assert!(!c.set_peer_read(1, "bob", a), "the marker never moves back");
        assert_eq!(c.peer_read(1, "bob"), Some(b));
        assert_eq!(c.peer_read(1, "carol"), None, "each person has their own marker");
    }

    #[test]
    fn unread_counts_other_peoples_messages_after_the_marker() {
        let c = Cache::open(":memory:").unwrap();
        c.put_message(&m(1, "bob", "1", "hi")).unwrap();
        c.put_message(&m(1, "me", "2", "mine")).unwrap();
        let third = c.put_message(&m(1, "bob", "3", "again")).unwrap();
        assert_eq!(c.unread(1, "me"), 2);
        assert!(c.set_read_upto(1, third - 1));
        assert_eq!(c.unread(1, "me"), 1);
        assert!(!c.set_read_upto(1, 1), "the marker never moves back");
        assert!(c.set_read_upto(1, third));
        assert_eq!(c.unread(1, "me"), 0);
    }

    #[test]
    fn outbox_is_ordered_dedupes_and_hides_control_rows() {
        let c = Cache::open(":memory:").unwrap();
        let o = |id: &str, ch, kind: &str| OutRow { client_id: id.into(), chat_id: ch, kind: kind.into(), content: "t".into(), reply_to: None, payload: "{}".into(), prepared: None };
        c.outbox_add(&o("a", 1, "msg"));
        c.outbox_add(&o("b", 2, "msg"));
        c.outbox_add(&o("c", 2, "read"));
        c.outbox_add(&o("a", 1, "msg"));
        assert_eq!(c.outbox_all().len(), 3);
        assert_eq!(c.outbox(None).len(), 2, "control rows are not shown as sending messages");
        assert_eq!(c.outbox(Some(2)).len(), 1);
        c.outbox_prepared("a", "[1]");
        assert_eq!(c.outbox_get("a").unwrap().prepared.as_deref(), Some("[1]"));
        assert!(c.outbox_remove("a") && !c.outbox_remove("a"));
    }

    #[test]
    fn sessions_pins_and_forgetting_a_peer() {
        let c = Cache::open(":memory:").unwrap();
        c.session_put("bob", 7, "idkey", "pickle1");
        c.session_put("bob", 7, "idkey", "pickle2");
        c.session_put("carol", 9, "other", "p");
        c.pin_put("bob", 7, "idkey");
        assert_eq!(c.session_get("bob", 7), Some(("idkey".into(), "pickle2".into())));
        assert_eq!(c.pin_get("bob", 7).as_deref(), Some("idkey"));
        c.forget_peer("bob");
        assert!(c.session_get("bob", 7).is_none() && c.pin_get("bob", 7).is_none());
        assert!(c.session_get("carol", 9).is_some(), "other peers are untouched");
        c.forget_peer("x'; DROP TABLE sessions; --");
        assert!(c.session_get("carol", 9).is_some());
    }

    #[test]
    fn processed_ids_are_remembered_and_pruned() {
        let c = Cache::open(":memory:").unwrap();
        c.mark_processed(5);
        assert!(c.is_processed(5) && !c.is_processed(6));
        c.mark_processed(5000);
        assert!(!c.is_processed(5), "ids far behind the newest are forgotten");
    }

    #[test]
    fn kv_roundtrip() {
        let c = Cache::open(":memory:").unwrap();
        assert_eq!(c.kv_get("x"), None);
        c.kv_set("x", "1");
        c.kv_set("x", "2");
        assert_eq!(c.kv_get("x").as_deref(), Some("2"));
    }

    #[test]
    fn an_old_schema_is_replaced() {
        let dir = std::env::temp_dir().join(format!("kokogram-schema-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("c.db");
        let _ = std::fs::remove_file(&path);
        {
            let raw = Connection::open(&path).unwrap();
            raw.execute_batch("CREATE TABLE messages(id INTEGER PRIMARY KEY, content TEXT); PRAGMA user_version=2;").unwrap();
        }
        let c = Cache::open(path.to_str().unwrap()).unwrap();
        assert!(c.put_message(&m(1, "a", "x", "works on the new schema")).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod seal_vector {
    use super::*;

    /// Captured from the build before the seal construction moved into the crypto crate, so the move can be checked
    /// rather than trusted. Two numbers and one row:
    ///
    /// - the subkey the outbox derives from a storage key of `[7u8; 32]`, which pins the derivation (its input, its label
    ///   and its hash) and would change if any of them did;
    /// - a sealed row produced by that build, which pins the nonce length, the associated data, the cipher and the
    ///   `enc:v1:` plus base64 format. The row must still open to its words after the move: a shipped build has queues
    ///   sealed exactly this way, and a construction that changed shape would make them unreadable on the next launch.
    const STORAGE_KEY: [u8; 32] = [7u8; 32];
    const PAYLOAD_KEY_HEX: &str = "6e0e6c3b54ad5099e927d667206775bcac9a5fd7bbb69d1ddf38a8f609e0505c";
    const SEALED_ROW: &str = "enc:v1:8+CG3H0ufESe1cMm8VuXxX4QMN9fOwyWFGOZjQfzACXowy8cJ4TUSuEuFUkaPg==";
    const ROW_PLAINTEXT: &str = "the captured words";

    /// A database of its own per test: two tests sharing one path is two tests fighting over one file, and cargo runs
    /// them in the same process at the same time. That is how this module failed in CI with "database is locked" after
    /// passing here, where the timing happened to differ.
    fn cache_with_key(name: &str) -> (Cache, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("koko-vector-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cache.db");
        let _ = std::fs::remove_file(&path);
        (Cache::open_with_key(path.to_str().unwrap(), STORAGE_KEY).unwrap(), dir)
    }

    #[test]
    fn the_outbox_subkey_is_derived_the_same_way_it_always_was() {
        let (c, dir) = cache_with_key("subkey");
        let hex: String = c.payload_key().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, PAYLOAD_KEY_HEX, "the subkey derivation changed, so every queue sealed by a shipped build is now unreadable");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_row_sealed_by_the_build_before_the_move_still_opens() {
        let (c, dir) = cache_with_key("row");
        assert_eq!(c.open_payload(SEALED_ROW), ROW_PLAINTEXT, "a row sealed by an earlier build has to open, or the move broke shipped queues");
        // And sealing still produces something the same reader takes back: the format is the reader's, not the writer's.
        let again = c.seal_payload(ROW_PLAINTEXT);
        assert!(again.starts_with(SEALED), "sealed rows still carry the format prefix: {again}");
        assert_eq!(c.open_payload(&again), ROW_PLAINTEXT, "and what this build seals, this build opens");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
