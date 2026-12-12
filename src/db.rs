use rusqlite::{Connection, Result};
pub fn open(path: &str) -> Result<Connection> {
    let c = Connection::open(path)?;
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
    CREATE TABLE IF NOT EXISTS users(id INTEGER PRIMARY KEY, phone TEXT UNIQUE NOT NULL, user TEXT UNIQUE NOT NULL, name TEXT NOT NULL, pass TEXT NOT NULL, bio TEXT NOT NULL DEFAULT '', music TEXT NOT NULL DEFAULT '');
    CREATE TABLE IF NOT EXISTS sessions(token TEXT PRIMARY KEY, uid INTEGER NOT NULL REFERENCES users(id), expires INTEGER NOT NULL);
    CREATE TABLE IF NOT EXISTS msgs(id INTEGER PRIMARY KEY AUTOINCREMENT, sender INTEGER NOT NULL REFERENCES users(id), rcpt INTEGER NOT NULL REFERENCES users(id), at INTEGER NOT NULL, text TEXT NOT NULL, delivered INTEGER NOT NULL DEFAULT 0);
    CREATE INDEX IF NOT EXISTS pair ON msgs(sender,rcpt,id);")?;
    Ok(c)
}
pub fn backup(c: &Connection, dir: &str, now: i64) -> std::result::Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    c.execute("VACUUM INTO ?1", [format!("{dir}/noct-{now}.db")])?;
    let mut all: Vec<_> = std::fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    all.sort();
    for old in all.iter().take(all.len().saturating_sub(10)) { std::fs::remove_file(old)?; }
    Ok(())
}
