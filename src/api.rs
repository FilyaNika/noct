use crate::auth;
use rusqlite::{params, Connection, OptionalExtension};
use std::{collections::HashMap, sync::{Mutex, MutexGuard}, time::{SystemTime, UNIX_EPOCH}};

pub const DEV: &str = "+999777000001";
#[derive(Debug)]
pub struct Fail(pub u16, pub &'static str);
impl From<rusqlite::Error> for Fail {
    fn from(e: rusqlite::Error) -> Self { eprintln!("db: {e}"); Fail(500, "Ошибка сервера") }
}
type Res = Result<String, Fail>;
pub struct App { db: Mutex<Connection>, hits: Mutex<HashMap<String, (i64, u32)>>, invite: String, dev: String }
impl App {
    pub fn new(c: Connection, invite: String, dev: String) -> Self { App { db: Mutex::new(c), hits: Default::default(), invite, dev } }
    pub fn conn(&self) -> MutexGuard<'_, Connection> { self.db.lock().unwrap_or_else(|e| e.into_inner()) }
    fn limit(&self, key: String, max: u32, secs: i64, now: i64) -> Result<(), Fail> {
        let mut h = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        if h.len() > 5000 { h.retain(|_, v| now - v.0 < 3600); }
        let v = h.entry(key).or_insert((now, 0));
        if now - v.0 >= secs { *v = (now, 0); }
        v.1 = v.1.saturating_add(1);
        if v.1 > max { Err(Fail(429, "Слишком много попыток, подождите")) } else { Ok(()) }
    }
}
pub fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "") }
fn bad(m: &'static str) -> Fail { Fail(400, m) }
fn field(s: &str, max: usize) -> Result<&str, Fail> {
    let s = s.trim();
    if s.chars().count() > max || s.chars().any(|c| c.is_control()) { Err(bad("Поле слишком длинное или содержит лишние символы")) } else { Ok(s) }
}
fn username(s: &str) -> Result<String, Fail> {
    let u = s.trim().trim_start_matches('@').to_lowercase();
    if (3..=20).contains(&u.len()) && u.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') { Ok(u) } else { Err(bad("Юзернейм: 3-20 символов, a-z, 0-9, _")) }
}
fn phone(s: &str) -> Result<String, Fail> {
    let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if (8..=15).contains(&d.len()) { Ok(format!("+{d}")) } else { Err(bad("Введите номер полностью")) }
}
fn card(c: &Connection, id: i64) -> Res {
    Ok(c.query_row("SELECT user,name,bio,music FROM users WHERE id=?1", [id], |r| Ok(format!("{id}\t{}\t{}\t{}\t{}",
        r.get::<_, String>(0)?, esc(&r.get::<_, String>(1)?), esc(&r.get::<_, String>(2)?), esc(&r.get::<_, String>(3)?))))?)
}
// только переписка между me и peer: это и есть проверка доступа
fn page(c: &Connection, me: i64, peer: i64, before: i64) -> Res {
    let mut q = c.prepare("SELECT id,sender,at,text,delivered FROM msgs WHERE ((sender=?1 AND rcpt=?2) OR (sender=?2 AND rcpt=?1)) AND id<?3 ORDER BY id DESC LIMIT 30")?;
    let rows = q.query_map(params![me, peer, before], |r| Ok(format!("m\t{peer}\t{}\t{}\t{}\t{}\t{}\n",
        (r.get::<_, i64>(1)? == me) as u8, r.get::<_, i64>(2)?, esc(&r.get::<_, String>(3)?), r.get::<_, i64>(0)?, r.get::<_, i64>(4)?)))?;
    let mut v = rows.collect::<Result<Vec<_>, _>>()?;
    v.reverse();
    Ok(v.concat())
}
fn session(c: &Connection, uid: i64, now: i64) -> Res {
    let t = auth::token();
    c.execute("DELETE FROM sessions WHERE expires<=?1", [now])?;
    c.execute("INSERT INTO sessions VALUES(?1,?2,?3)", params![auth::digest(&t), uid, now + auth::SESSION_SECS])?;
    Ok(t)
}
pub fn handle(app: &App, cmd: &str, a: &[&str], now: i64) -> Res {
    let g = |i: usize| a.get(i).copied().unwrap_or("");
    match cmd {
        "reg" => {
            app.limit("reg".into(), 20, 3600, now)?;
            let (p, u, name, pass) = (phone(g(0))?, username(g(1))?, field(g(2), 40)?, g(3));
            let need = if p == DEV { &app.dev } else { &app.invite };
            if need.is_empty() || g(4).trim() != need.as_str() { return Err(Fail(403, "Неверный код приглашения")); }
            if name.is_empty() || !(10..=128).contains(&pass.chars().count()) { return Err(bad("Нужны имя и пароль от 10 символов")); }
            let h = auth::hash(pass).ok_or(Fail(500, "Ошибка сервера"))?;
            let c = app.conn();
            let n = c.execute("INSERT OR IGNORE INTO users(phone,user,name,pass) VALUES(?1,?2,?3,?4)", params![p, u, name, h])?;
            if n == 0 { return Err(Fail(409, "Номер или юзернейм занят")); }
            session(&c, c.last_insert_rowid(), now)
        }
        "login" => {
            let (p, pass) = (phone(g(0))?, g(1));
            app.limit("auth".into(), 30, 60, now)?;
            app.limit(format!("l{p}"), 5, 300, now)?;
            if pass.len() > 512 { return Err(bad("Слишком длинный пароль")); }
            let c = app.conn();
            let row: Option<(i64, String)> = c.query_row("SELECT id,pass FROM users WHERE phone=?1", [&p], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
            match row {
                Some((id, h)) if auth::verify(pass, &h) => session(&c, id, now),
                found => { if found.is_none() { let _ = auth::hash(pass); } Err(Fail(401, "Неверный номер или пароль")) }
            }
        }
        _ => {
            let key = auth::digest(g(0));
            let c = app.conn();
            let me: i64 = c.query_row("SELECT uid FROM sessions WHERE token=?1 AND expires>?2", params![key, now], |r| r.get(0)).optional()?.ok_or(Fail(401, "AUTH"))?;
            app.limit(format!("u{me}"), 150, 60, now)?;
            match cmd {
                "logout" => { c.execute("DELETE FROM sessions WHERE token=?1", [key])?; Ok(String::new()) }
                "sync" => {
                    c.execute("UPDATE msgs SET delivered=1 WHERE rcpt=?1 AND delivered=0", [me])?;
                    let ph: String = c.query_row("SELECT phone FROM users WHERE id=?1", [me], |r| r.get(0))?;
                    let mut out = format!("me\t{}\t{ph}\n", card(&c, me)?);
                    let mut q = c.prepare("SELECT DISTINCT CASE WHEN sender=?1 THEN rcpt ELSE sender END FROM msgs WHERE sender=?1 OR rcpt=?1")?;
                    let peers = q.query_map([me], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()?;
                    for p in peers { out += &format!("u\t{}\n", card(&c, p)?); out += &page(&c, me, p, i64::MAX)?; }
                    Ok(out)
                }
                "history" => page(&c, me, g(1).parse().map_err(|_| bad("Неверный чат"))?, g(2).parse().map_err(|_| bad("Неверная страница"))?),
                "find" => {
                    let u = username(g(1))?;
                    let id: i64 = c.query_row("SELECT id FROM users WHERE user=?1", [u], |r| r.get(0)).optional()?.ok_or(Fail(404, "Такого юзернейма нет"))?;
                    card(&c, id)
                }
                "send" => {
                    let to: i64 = g(1).parse().map_err(|_| bad("Нет получателя"))?;
                    let text = a.get(2..).unwrap_or(&[]).join("\n");
                    if to == me { return Err(bad("Себе писать нельзя")); }
                    if text.trim().is_empty() || text.chars().count() > 1000 { return Err(bad("Сообщение: от 1 до 1000 символов")); }
                    card(&c, to).map_err(|_| Fail(404, "Нет получателя"))?;
                    c.execute("INSERT INTO msgs(sender,rcpt,at,text) VALUES(?1,?2,?3,?4)", params![me, to, now, text])?;
                    Ok(c.last_insert_rowid().to_string())
                }
                "save" => {
                    let (u, name, bio, music) = (username(g(1))?, field(g(2), 40)?, field(g(3), 200)?, field(g(4), 100)?);
                    if name.is_empty() { return Err(bad("Введите имя")); }
                    let n = c.execute("UPDATE OR IGNORE users SET user=?1,name=?2,bio=?3,music=?4 WHERE id=?5", params![u, name, bio, music, me])?;
                    if n == 0 { Err(Fail(409, "Юзернейм занят")) } else { Ok(String::new()) }
                }
                _ => Err(Fail(404, "Неизвестная команда")),
            }
        }
    }
}
