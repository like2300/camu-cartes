//! Serveur de développement : l'interface dans un navigateur, avec le vrai
//! moteur Rust et une base en mémoire. Uniquement sur 127.0.0.1.
use camu_core::{app::App, call, store::Store, Shared};
use std::sync::{Arc, Mutex};
use tiny_http::{Header, Method, Response, Server};

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("dist".into());
    let port = std::env::args().nth(2).unwrap_or("4180".into());
    let app: Shared = Arc::new(Mutex::new(App::with(Store::memory().unwrap())));
    let srv = Server::http(format!("127.0.0.1:{port}")).unwrap();
    println!("http://127.0.0.1:{port}");
    for mut r in srv.incoming_requests() {
        let url = r.url().split('?').next().unwrap().to_string();
        if *r.method() == Method::Post {
            let mut b = String::new();
            let _ = r.as_reader().read_to_string(&mut b);
            let out = match call(&app, url.trim_start_matches("/api/"), serde_json::from_str(&b).unwrap_or_default()) {
                Ok(v) => Response::from_string(v.to_string()),
                Err(e) => Response::from_string(e).with_status_code(400),
            };
            let _ = r.respond(out);
            continue;
        }
        let f = if url == "/" || url.contains("..") { "/index.html" } else { &url };
        let mime = match f.rsplit('.').next() { Some("html") => "text/html; charset=utf-8", Some("js") => "text/javascript", Some("css") => "text/css", Some("svg") => "image/svg+xml", Some("png") => "image/png", _ => "application/octet-stream" };
        let _ = match std::fs::read(format!("{dir}{f}")) {
            Ok(d) => r.respond(Response::from_data(d).with_header(Header::from_bytes("Content-Type", mime).unwrap())),
            Err(_) => r.respond(Response::from_string("404").with_status_code(404)),
        };
    }
}
