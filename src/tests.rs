use crate::{api::{handle, App}, auth, db};

const P: &str = "long-password-1";
fn app(path: &str) -> App { App::new(db::open(path).unwrap(), "invite-code".into(), "".into()) }
fn reg(a: &App, n: u8, user: &str) -> String { handle(a, "reg", &[&format!("+7900000000{n}"), user, "Имя", P, "invite-code"], 100).unwrap() }
fn code(a: &App, cmd: &str, args: &[&str], now: i64) -> u16 { handle(a, cmd, args, now).err().map_or(200, |e| e.0) }

#[test]
fn accounts() {
    let a = app(":memory:");
    reg(&a, 1, "alice");
    assert_eq!(code(&a, "login", &["+79000000001", P], 100), 200);
    assert_eq!(code(&a, "login", &["+79000000001", "wrong"], 100), 401);
    assert_eq!(code(&a, "reg", &["+79000000002", "alice", "B", P, "invite-code"], 100), 409);
    assert_eq!(code(&a, "reg", &["+79000000003", "carl", "C", P, "nope"], 100), 403);
    assert_eq!(code(&a, "reg", &["1", "x"], 100), 400);
    for _ in 0..6 { code(&a, "login", &["+79000000001", "wrong"], 100); }
    assert_eq!(code(&a, "login", &["+79000000001", P], 100), 429);
}
#[test]
fn messages_access_and_expiry() {
    let a = app(":memory:");
    let (x, y, z) = (reg(&a, 1, "alice"), reg(&a, 2, "bob"), reg(&a, 3, "eve"));
    let bob = handle(&a, "find", &[&x, "@bob"], 101).unwrap();
    let id = bob.split('\t').next().unwrap();
    handle(&a, "send", &[&x, id, "привет", "мир\tтут"], 101).unwrap();
    assert!(handle(&a, "sync", &[&y], 102).unwrap().contains("привет\\nмир\\tтут"));
    assert!(!handle(&a, "sync", &[&z], 102).unwrap().contains("привет"));
    assert!(!handle(&a, "history", &[&z, id, "999"], 102).unwrap().contains("привет"));
    assert_eq!(code(&a, "send", &[&y, id, "себе"], 102), 400);
    assert_eq!(code(&a, "history", &[&x, "abc", "1"], 102), 400);
    assert_eq!(code(&a, "sync", &[&x], 100 + auth::SESSION_SECS), 401);
    handle(&a, "logout", &[&y], 103).unwrap();
    assert_eq!(code(&a, "sync", &[&y], 103), 401);
}
#[test]
fn persistence() {
    let path = std::env::temp_dir().join(format!("noct-{}.db", auth::token()));
    let p = path.to_str().unwrap();
    reg(&app(p), 1, "alice");
    assert_eq!(code(&app(p), "login", &["+79000000001", P], 200), 200);
    let _ = std::fs::remove_file(path);
}
