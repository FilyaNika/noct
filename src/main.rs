mod api;
mod auth;
mod db;
#[cfg(test)]
mod tests;
use std::{io::Read, sync::Arc, thread, time::Duration};
use tiny_http::{Header, Method, Response, Server};

fn main() {
    let invite = std::env::var("NOCT_INVITE").ok().filter(|s| s.len() >= 8).unwrap_or_else(|| auth::token()[..12].to_string());
    println!("Код приглашения: {invite}");
    let dev = std::env::var("NOCT_DEV_KEY").unwrap_or_default();
    let app = Arc::new(api::App::new(db::open("noct.db").expect("база не открылась"), invite, dev));
    let bg = app.clone();
    thread::spawn(move || loop {
        if let Err(e) = db::backup(&bg.conn(), "backups", api::now()) { eprintln!("backup: {e}"); }
        thread::sleep(Duration::from_secs(6 * 3600));
    });
    let addr = std::env::var("NOCT_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let server = Server::http(&addr).expect("порт занят");
    println!("Noct: http://{addr}");
    for mut req in server.incoming_requests() {
        let app = app.clone();
        thread::spawn(move || {
            let url = req.url().to_string();
            let method = req.method().clone();
            let (code, kind, body) = match (&method, url.strip_prefix("/api/")) {
                (Method::Get, None) if url == "/" => (200, "text/html", include_str!("../index.html").to_string()),
                (Method::Post, Some(cmd)) => {
                    let mut s = String::new();
                    let big = req.body_length().map_or(false, |n| n > 8192);
                    if big || Read::take(req.as_reader(), 8193).read_to_string(&mut s).is_err() || s.len() > 8192 {
                        (413, "text/plain", "ERR\nСлишком большой или неверный запрос".into())
                    } else {
                        let args: Vec<&str> = s.split('\n').collect();
                        match api::handle(&app, cmd, &args, api::now()) {
                            Ok(x) => (200, "text/plain", format!("OK\n{x}")),
                            Err(e) => (e.0, "text/plain", format!("ERR\n{}", e.1)),
                        }
                    }
                }
                _ => (404, "text/plain", "ERR\nНе найдено".into()),
            };
            let header = |k: &str, v: &str| Header::from_bytes(k, v).expect("header");
            let res = Response::from_string(body).with_status_code(code as u16)
                .with_header(header("Content-Type", &format!("{kind}; charset=utf-8")))
                .with_header(header("X-Content-Type-Options", "nosniff"))
                .with_header(header("Cache-Control", "no-store"));
            if let Err(e) = req.respond(res) { eprintln!("ответ: {e}"); }
        });
    }
}
