//! Local SQLite cache: messages (with FTS5), the outbox, and a small key-value table.
//! One connection behind a mutex; everything here is a short query.
use kokogram_protocol::Message;
use rusqlite::{params, Connection, OptionalExtension};
use std::sync::Mutex;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY, channel_id INTEGER NOT NULL, author TEXT NOT NULL, client_id TEXT NOT NULL, content TEXT NOT NULL, reply_to INTEGER, created INTEGER NOT NULL, edited INTEGER, deleted INTEGER NOT NULL DEFAULT 0);
CREATE INDEX IF NOT EXISTS msg_ch ON messages(channel_id, id);
CREATE VIRTUAL TABLE IF NOT EXISTS msg_fts USING fts5(content, content='messages', content_rowid='id');
CREATE TRIGGER IF NOT EXISTS msg_ai AFTER INSERT ON messages BEGIN INSERT INTO msg_fts(rowid, content) VALUES(new.id, new.content); END;
CREATE TRIGGER IF NOT EXISTS msg_ad AFTER DELETE ON messages BEGIN INSERT INTO msg_fts(msg_fts, rowid, content) VALUES('delete', old.id, old.content); END;
CREATE TRIGGER IF NOT EXISTS msg_au AFTER UPDATE ON messages BEGIN INSERT INTO msg_fts(msg_fts, rowid, content) VALUES('delete', old.id, old.content); INSERT INTO msg_fts(rowid, content) VALUES(new.id, new.content); END;
CREATE TABLE IF NOT EXISTS outbox(client_id TEXT PRIMARY KEY, channel_id INTEGER NOT NULL, content TEXT NOT NULL, reply_to INTEGER, created INTEGER NOT NULL);
";

#[derive(Debug, Clone, PartialEq)]
pub struct OutboxItem {
    pub client_id: String,
    pub channel_id: i64,
    pub content: String,
    pub reply_to: Option<i64>,
}

pub struct Cache(Mutex<Connection>);

fn row_msg(r: &rusqlite::Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        channel_id: r.get(1)?,
        author: r.get(2)?,
        client_id: r.get(3)?,
        content: r.get(4)?,
        reply_to: r.get(5)?,
        created: r.get(6)?,
        edited: r.get(7)?,
        deleted: r.get::<_, i64>(8)? != 0,
    })
}

const COLS: &str = "id,channel_id,author,client_id,content,reply_to,created,edited,deleted";

/// Turns user text into a safe FTS5 query: every word quoted, the last one a prefix match.
pub fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q.split_whitespace().map(|w| format!("\"{}\"", w.replace('"', "\"\""))).collect();
    let last = words.len().checked_sub(1)?;
    Some(words.iter().enumerate().map(|(i, w)| if i == last { format!("{w}*") } else { w.clone() }).collect::<Vec<_>>().join(" "))
}

impl Cache {
    pub fn open(path: &str) -> rusqlite::Result<Cache> {
        let c = Connection::open(path)?;
        c.pragma_update(None, "journal_mode", "WAL")?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        c.pragma_update(None, "cache_size", -1000)?;
        c.execute_batch(SCHEMA)?;
        Ok(Cache(Mutex::new(c)))
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn kv_get(&self, k: &str) -> Option<String> {
        self.c().query_row("SELECT v FROM kv WHERE k=?", [k], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn kv_set(&self, k: &str, v: &str) {
        let _ = self.c().execute("INSERT INTO kv VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=?2", [k, v]);
    }

    pub fn put_messages(&self, list: &[Message]) {
        let mut c = self.c();
        let Ok(tx) = c.transaction() else { return };
        for m in list {
            let content = if m.deleted { "" } else { m.content.as_str() };
            let _ = tx.execute(
                "INSERT INTO messages(id,channel_id,author,client_id,content,reply_to,created,edited,deleted) VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET content=excluded.content, edited=excluded.edited, deleted=excluded.deleted",
                params![m.id, m.channel_id, m.author, m.client_id, content, m.reply_to, m.created, m.edited, m.deleted as i64],
            );
        }
        let _ = tx.commit();
    }

    pub fn mark_deleted(&self, id: i64) {
        let _ = self.c().execute("UPDATE messages SET deleted=1, content='' WHERE id=?", [id]);
    }

    /// Newest `limit` messages older than `before`, returned oldest first.
    pub fn messages(&self, channel: i64, before: Option<i64>, limit: usize) -> Vec<Message> {
        let c = self.c();
        let Ok(mut s) = c.prepare(&format!("SELECT {COLS} FROM messages WHERE channel_id=? AND id<? ORDER BY id DESC LIMIT ?")) else { return vec![] };
        let mut v: Vec<Message> = s.query_map(params![channel, before.unwrap_or(i64::MAX), limit as i64], row_msg).map(|it| it.flatten().collect()).unwrap_or_default();
        v.reverse();
        v
    }

    pub fn newest_id(&self, channel: i64) -> i64 {
        self.c().query_row("SELECT COALESCE(MAX(id),0) FROM messages WHERE channel_id=?", [channel], |r| r.get(0)).unwrap_or(0)
    }

    pub fn clear_messages(&self) {
        let _ = self.c().execute_batch("DELETE FROM messages");
    }

    pub fn clear_all(&self) {
        let _ = self.c().execute_batch("DELETE FROM messages; DELETE FROM outbox; DELETE FROM kv;");
    }

    pub fn outbox_add(&self, o: &OutboxItem) {
        let _ = self.c().execute("INSERT OR IGNORE INTO outbox VALUES(?,?,?,?,strftime('%s','now'))", params![o.client_id, o.channel_id, o.content, o.reply_to]);
    }

    pub fn outbox_remove(&self, client_id: &str) -> bool {
        self.c().execute("DELETE FROM outbox WHERE client_id=?", [client_id]).map(|n| n > 0).unwrap_or(false)
    }

    pub fn outbox(&self, channel: Option<i64>) -> Vec<OutboxItem> {
        let c = self.c();
        let Ok(mut s) = c.prepare("SELECT client_id,channel_id,content,reply_to FROM outbox WHERE (?1 IS NULL OR channel_id=?1) ORDER BY created, rowid") else { return vec![] };
        s.query_map([channel], |r| Ok(OutboxItem { client_id: r.get(0)?, channel_id: r.get(1)?, content: r.get(2)?, reply_to: r.get(3)? })).map(|it| it.flatten().collect()).unwrap_or_default()
    }

    /// Full-text search over cached messages. `channels` limits the scope (a server's channels or one channel).
    pub fn search(&self, query: &str, channels: &[i64], limit: usize) -> Vec<Message> {
        let Some(q) = fts_query(query) else { return vec![] };
        let ids = channels.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(",");
        let scope = if channels.is_empty() { String::new() } else { format!("AND m.channel_id IN ({ids})") };
        let c = self.c();
        let sql = format!("SELECT {} FROM msg_fts f JOIN messages m ON m.id=f.rowid WHERE msg_fts MATCH ?1 AND m.deleted=0 {scope} ORDER BY m.id DESC LIMIT ?2", COLS.split(',').map(|x| format!("m.{x}")).collect::<Vec<_>>().join(","));
        let Ok(mut s) = c.prepare(&sql) else { return vec![] };
        s.query_map(params![q, limit as i64], row_msg).map(|it| it.flatten().collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: i64, ch: i64, text: &str) -> Message {
        Message { id, channel_id: ch, author: "a".into(), client_id: format!("c{id}"), content: text.into(), reply_to: None, created: id, edited: None, deleted: false }
    }

    #[test]
    fn pages_newest_first_in_order() {
        let c = Cache::open(":memory:").unwrap();
        c.put_messages(&(1..=10).map(|i| m(i, 1, "x")).collect::<Vec<_>>());
        c.put_messages(&[m(11, 2, "other")]);
        let page = c.messages(1, None, 4);
        assert_eq!(page.iter().map(|x| x.id).collect::<Vec<_>>(), [7, 8, 9, 10]);
        let older = c.messages(1, Some(7), 4);
        assert_eq!(older.iter().map(|x| x.id).collect::<Vec<_>>(), [3, 4, 5, 6]);
        assert_eq!(c.newest_id(1), 10);
    }

    #[test]
    fn upsert_applies_edits_and_deletes_and_fts_follows() {
        let c = Cache::open(":memory:").unwrap();
        c.put_messages(&[m(1, 1, "hello world")]);
        assert_eq!(c.search("hello", &[], 10).len(), 1);
        let mut e = m(1, 1, "goodbye world");
        e.edited = Some(5);
        c.put_messages(&[e]);
        assert!(c.search("hello", &[], 10).is_empty());
        assert_eq!(c.search("goodb", &[], 10).len(), 1, "prefix match on the last word");
        c.mark_deleted(1);
        assert!(c.search("goodbye", &[], 10).is_empty());
    }

    #[test]
    fn search_scope_and_hostile_input() {
        let c = Cache::open(":memory:").unwrap();
        c.put_messages(&[m(1, 1, "alpha beta"), m(2, 2, "alpha gamma")]);
        assert_eq!(c.search("alpha", &[], 10).len(), 2);
        assert_eq!(c.search("alpha", &[2], 10).iter().map(|x| x.id).collect::<Vec<_>>(), [2]);
        assert!(c.search("\"unbalanced AND (", &[], 10).is_empty());
        assert!(c.search("   ", &[], 10).is_empty());
    }

    #[test]
    fn outbox_is_ordered_and_dedupes_client_ids() {
        let c = Cache::open(":memory:").unwrap();
        let o = |id: &str, ch| OutboxItem { client_id: id.into(), channel_id: ch, content: "t".into(), reply_to: None };
        c.outbox_add(&o("a", 1));
        c.outbox_add(&o("b", 2));
        c.outbox_add(&o("a", 1));
        assert_eq!(c.outbox(None).len(), 2);
        assert_eq!(c.outbox(Some(2)).len(), 1);
        assert!(c.outbox_remove("a") && !c.outbox_remove("a"));
    }

    #[test]
    fn kv_roundtrip() {
        let c = Cache::open(":memory:").unwrap();
        assert_eq!(c.kv_get("x"), None);
        c.kv_set("x", "1");
        c.kv_set("x", "2");
        assert_eq!(c.kv_get("x").as_deref(), Some("2"));
    }
}
