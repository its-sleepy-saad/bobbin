//! Local storage. One SQLite file next to the app's data; nothing leaves the PC.
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS kv (k TEXT PRIMARY KEY, v TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS event (
               ts INTEGER NOT NULL, source TEXT, url TEXT, title TEXT, exe TEXT, verdict TEXT, task TEXT);
             CREATE INDEX IF NOT EXISTS event_ts ON event(ts);
             CREATE TABLE IF NOT EXISTS nudge (
               ts INTEGER NOT NULL, id TEXT, kind TEXT, choice TEXT, task TEXT);",
        )?;
        Ok(Db { conn })
    }

    pub fn memory() -> Self {
        Db::open(Path::new(":memory:")).expect("in-memory db")
    }

    pub fn get(&self, k: &str) -> Option<String> {
        self.conn.query_row("SELECT v FROM kv WHERE k=?1", params![k], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set(&self, k: &str, v: &str) {
        let _ = self.conn.execute("INSERT INTO kv(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v", params![k, v]);
    }

    pub fn event(&self, ts: i64, source: &str, url: &str, title: &str, exe: &str, verdict: &str, task: &str) {
        let _ = self.conn.execute(
            "INSERT INTO event(ts,source,url,title,exe,verdict,task) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![ts, source, url, title, exe, verdict, task],
        );
    }

    pub fn nudge(&self, ts: i64, id: &str, kind: &str, choice: &str, task: &str) {
        let _ = self.conn.execute("INSERT INTO nudge(ts,id,kind,choice,task) VALUES(?1,?2,?3,?4,?5)", params![ts, id, kind, choice, task]);
    }

    /// Pages seen recently, newest first, for the search bar's "Recent" rows.
    /// Programs by time in front (one row per tick), most first.
    pub fn top_exes(&self, since: i64, limit: usize) -> Vec<String> {
        let mut out = vec![];
        if let Ok(mut st) = self.conn.prepare("SELECT lower(exe), COUNT(*) c FROM event WHERE ts>=?1 AND exe<>'' GROUP BY lower(exe) ORDER BY c DESC LIMIT ?2") {
            if let Ok(rows) = st.query_map(params![since, limit as i64], |r| r.get::<_, String>(0)) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    pub fn recent_pages(&self, since: i64, limit: usize) -> Vec<(String, String)> {
        let mut out = vec![];
        if let Ok(mut st) = self.conn.prepare(
            "SELECT url, title, MAX(ts) m FROM event WHERE ts>=?1 AND source='browser' AND url LIKE 'http%' AND title<>'' GROUP BY url ORDER BY m DESC LIMIT ?2",
        ) {
            if let Ok(rows) = st.query_map(params![since, limit as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                out.extend(rows.flatten());
            }
        }
        out
    }

    /// Delete everything older than `before` (minutes). Used by "delete history".
    pub fn forget_before(&self, before: i64) {
        let _ = self.conn.execute("DELETE FROM event WHERE ts<?1", params![before]);
    }
}
