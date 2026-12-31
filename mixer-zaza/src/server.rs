//! Servidor local de la interfaz. Solo responde a quien tenga la clave de esta ejecución, así que
//! ninguna web abierta en el navegador puede manejar el mezclador.
use crate::app::App;
use crate::model::Config;
use crate::{backend, fx, recorder, store, voices};
use serde_json::{json, Value};
use std::io::Read;
use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::Arc;
use std::time::Duration;
use tiny_http::{Header, Method, Request, Response, Server};

pub const REMOTE_PORT: u16 = 47800;

pub fn token() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("generador aleatorio del sistema");
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// Devuelve la dirección que debe abrir la ventana.
pub fn start(app: Arc<App>) -> Result<String, String> {
    let port = std::env::var("ZAZA_PUERTO").unwrap_or("0".into());
    let s = Server::http(format!("127.0.0.1:{port}")).map_err(|e| format!("No se puede abrir la interfaz: {e}"))?;
    let t = std::env::var("ZAZA_CLAVE").unwrap_or_else(|_| token());
    let url = format!("http://127.0.0.1:{}/?t={t}", s.server_addr().to_ip().unwrap().port());
    serve(app.clone(), Arc::new(s), t, false, Arc::new(AtomicBool::new(false)));
    std::thread::spawn(move || remote(app));
    Ok(url)
}

fn serve(app: Arc<App>, s: Arc<Server>, t: String, remote: bool, stop: Arc<AtomicBool>) {
    for _ in 0..3 {
        let (app, s, t, stop) = (app.clone(), s.clone(), t.clone(), stop.clone());
        std::thread::spawn(move || while !stop.load(Relaxed) && !app.quit.load(Relaxed) {
            if let Ok(Some(rq)) = s.recv_timeout(Duration::from_millis(500)) {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(&app, rq, &t, remote)));
            }
        });
    }
}

pub fn remote_token() -> String {
    let p = store::base().join("clave-movil.txt");
    match std::fs::read_to_string(&p) {
        Ok(t) if t.len() == 32 => t,
        _ => { let t = token(); let _ = std::fs::write(&p, &t); t }
    }
}
/// Enciende o apaga el acceso desde el móvil según la configuración.
fn remote(app: Arc<App>) {
    let mut on: Option<Arc<AtomicBool>> = None;
    let mut failed = false;
    while !app.quit.load(Relaxed) {
        let want = app.cfg.lock().unwrap().remote;
        if !want { failed = false; }
        if want && on.is_none() && !failed {
            match Server::http(("0.0.0.0", REMOTE_PORT)) {
                Ok(s) => { let st = Arc::new(AtomicBool::new(false)); serve(app.clone(), Arc::new(s), remote_token(), true, st.clone()); on = Some(st); }
                Err(e) => { failed = true; app.say(format!("No se puede abrir el control desde el móvil: {e}")); }
            }
        } else if !want { if let Some(s) = on.take() { s.store(true, Relaxed); } }
        std::thread::sleep(Duration::from_millis(400));
    }
}
fn lan_ip() -> Option<IpAddr> {
    // No envía nada: solo pregunta a Windows por qué tarjeta saldría.
    let u = UdpSocket::bind("0.0.0.0:0").ok()?;
    u.connect("192.0.2.1:9").ok()?;
    Some(u.local_addr().ok()?.ip())
}

/// Lo único que puede cambiar un móvil.
const REMOTE_KEYS: [&str; 8] = ["gain", "mute", "solo", "voice", "voice_on", "fx_on", "buses", "outs"];

fn handle(app: &Arc<App>, mut rq: Request, tok: &str, remote: bool) {
    let url = rq.url().to_string();
    let (path, query) = url.split_once('?').unwrap_or((&url, ""));
    let path = path.to_string();
    let given = rq.headers().iter().find(|h| h.field.equiv("X-Zaza")).map(|h| h.value.to_string())
        .or_else(|| if path == "/" { query.split('&').find_map(|q| q.strip_prefix("t=")).map(String::from) } else { None }).unwrap_or_default();
    if !same(&given, tok) {
        if remote { std::thread::sleep(Duration::from_millis(300)); }
        return send(rq, 403, "text/plain; charset=utf-8", "Acceso no permitido. Abre Mixer Zaza desde su ventana o escanea el código.".into());
    }
    let mut body = Value::Null;
    if *rq.method() == Method::Post {
        let mut s = String::new();
        if rq.as_reader().take(1_000_000).read_to_string(&mut s).is_err() { return send(rq, 400, "text/plain", "".into()); }
        body = serde_json::from_str(&s).unwrap_or(Value::Null);
    }
    if path == "/" {
        let html = include_str!("../ui/index.html").replace("/*CSS*/", include_str!("../ui/style.css")).replace("/*JS*/", include_str!("../ui/app.js"));
        return send(rq, 200, "text/html; charset=utf-8", html);
    }
    let post = *rq.method() == Method::Post;
    match api(app, &path, post, &body, remote) {
        Ok(v) => send(rq, 200, "application/json", v.to_string()),
        Err(e) => send(rq, 400, "application/json", json!({"error": e}).to_string()),
    }
}
fn send(rq: Request, code: u16, ct: &str, body: String) {
    let h = |k: &str, v: &str| Header::from_bytes(k, v).unwrap();
    let _ = rq.respond(Response::from_string(body).with_status_code(code).with_header(h("Content-Type", ct))
        .with_header(h("Cache-Control", "no-store")).with_header(h("Referrer-Policy", "no-referrer")).with_header(h("X-Frame-Options", "DENY"))
        .with_header(h("Content-Security-Policy", "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self'")));
}

fn profile(name: &str) -> Result<std::path::PathBuf, String> {
    let n = recorder::file_safe(name);
    if name.trim().is_empty() || n.chars().count() > 40 { return Err("Pon un nombre de hasta 40 letras".into()); }
    Ok(store::base().join("perfiles").join(format!("{n}.json")))
}

fn api(app: &Arc<App>, path: &str, post: bool, b: &Value, remote: bool) -> Result<Value, String> {
    let s = |k: &str| b[k].as_str().ok_or_else(|| format!("Falta {k}"));
    let ok = json!({"ok": true});
    Ok(match (post, path) {
        (false, "/api/boot") => json!({"fx": fx::SPECS, "voices": voices::all(), "remote": remote, "version": env!("CARGO_PKG_VERSION")}),
        (false, "/api/state") => app.state(),
        (false, "/api/config") => json!({"rev": app.rev.load(Relaxed), "c": *app.cfg.lock().unwrap()}),
        (false, "/api/devices") => app.devs.lock().unwrap().clone(),
        (false, "/api/profiles") => {
            let mut v: Vec<String> = std::fs::read_dir(store::base().join("perfiles")).into_iter().flatten().flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| Some(e.path().file_stem()?.to_str()?.to_string())).collect();
            v.sort();
            json!(v)
        }
        (true, "/api/set") => {
            let p = b["path"].as_array().ok_or("Falta path")?;
            if remote {
                let key = p.get(2).and_then(|k| k.as_str()).unwrap_or("");
                if !["strips", "outs", "buses"].contains(&p[0].as_str().unwrap_or("")) || !REMOTE_KEYS.contains(&key) { return Err("Eso solo se puede cambiar en el PC".into()); }
            }
            app.set(p, b["value"].clone())?;
            ok
        }
        (true, "/api/action") => { app.action(s("a")?)?; ok }
        (true, "/api/app") => {
            backend::set_app(s("exe")?, b["vol"].as_f64().map(|v| v.clamp(0.0, 1.0) as f32), b["mute"].as_bool())?;
            ok
        }
        (true, _) if remote => return Err("Eso solo se puede hacer en el PC".into()),
        (true, "/api/profile") => {
            let p = profile(s("name")?)?;
            match s("do")? {
                "save" => store::write(&p, &app.cfg.lock().unwrap().clone()).map_err(|e| e.to_string())?,
                "load" => {
                    if !p.exists() { return Err("Ese perfil no existe".into()); }
                    let n = store::load(&p);
                    // Los atajos, la carpeta y el móvil son del PC, no de cada perfil.
                    app.update(|c| *c = Config { hotkeys: c.hotkeys.clone(), rec_dir: c.rec_dir.clone(), remote: c.remote, ..n });
                }
                "delete" => { let _ = std::fs::remove_file(p.with_extension("bak")); std::fs::remove_file(&p).map_err(|e| e.to_string())? }
                _ => return Err("?".into()),
            }
            ok
        }
        (true, "/api/open") => {
            match s("what")? {
                "rec" => { let d = app.rec_root(); let _ = std::fs::create_dir_all(&d); backend::open(&d.to_string_lossy()) }
                "calls" => backend::open_calls(),
                "cable" => backend::open("https://vb-audio.com/Cable/"),
                "log" => backend::open(&store::base().join("registro.txt").to_string_lossy()),
                _ => return Err("?".into()),
            }
            ok
        }
        (true, "/api/newkey") => {
            let _ = std::fs::remove_file(store::base().join("clave-movil.txt"));
            app.update(|c| c.remote = false);
            ok
        }
        (false, "/api/qr") if !remote => {
            let ip = lan_ip().ok_or("El PC no está conectado a ninguna red")?;
            let url = format!("http://{ip}:{REMOTE_PORT}/?t={}", remote_token());
            let svg = qrcode::QrCode::new(&url).map_err(|e| e.to_string())?.render::<qrcode::render::svg::Color>().min_dimensions(220, 220).build();
            json!({"url": url, "svg": svg})
        }
        _ => return Err("No existe".into()),
    })
}
