//! Une todo: configuración, hilo de mezcla, supervisor, grabación y acciones.
use crate::drift::Ring;
use crate::mixer::*;
use crate::model::*;
use crate::streams::{Key, Supervisor};
use crate::{backend, recorder, store, voices, BLOCK, SR};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct App {
    pub cfg: Mutex<Config>,
    pub rev: AtomicU64,
    dirty: AtomicBool,
    tx: Mutex<Sender<Cmd>>,
    pub meters: Arc<Meters>,
    sup: Mutex<Supervisor>,
    rec: Mutex<Option<recorder::Recording>>,
    pub notice: Mutex<(u64, String)>,
    pub devs: Mutex<Value>,
    pub quit: AtomicBool,
}

impl App {
    pub fn start() -> Arc<App> {
        let cfg = store::load(&store::base().join("config.json"));
        let (tx, rx) = channel();
        let meters = Meters::new();
        let mixer = Mixer::new(cfg.clone(), meters.clone());
        let a = Arc::new(App {
            cfg: Mutex::new(cfg), rev: AtomicU64::new(1), dirty: AtomicBool::new(false), tx: Mutex::new(tx.clone()),
            meters, sup: Mutex::new(Supervisor::new(tx)), rec: Mutex::new(None), notice: Mutex::new((0, String::new())),
            devs: Mutex::new(json!({"ins": [], "outs": [], "apps": []})), quit: AtomicBool::new(false),
        });
        let b = a.clone();
        std::thread::Builder::new().name("mezcla".into()).spawn(move || mix_loop(mixer, rx, b)).expect("hilo de mezcla");
        let b = a.clone();
        std::thread::spawn(move || b.housekeeping());
        let b = a.clone();
        std::thread::spawn(move || while !b.quit.load(Relaxed) {
            let v = std::panic::catch_unwind(backend::scan).unwrap_or(Value::Null);
            if v.is_object() { *b.devs.lock().unwrap() = v; }
            std::thread::sleep(Duration::from_millis(1500));
        });
        a
    }

    pub fn say(&self, m: impl Into<String>) {
        let m = m.into();
        store::log(&m);
        let mut n = self.notice.lock().unwrap();
        *n = (n.0 + 1, m);
    }

    fn housekeeping(&self) {
        let (mut seen, mut since) = (0, Instant::now());
        while !self.quit.load(Relaxed) {
            let c = self.cfg.lock().unwrap().clone();
            self.sup.lock().unwrap().sync(&c);
            let rev = self.rev.load(Relaxed);
            if rev != seen { seen = rev; since = Instant::now(); }
            if self.dirty.load(Relaxed) && since.elapsed() > Duration::from_millis(600) { self.save(); }
            let broken = self.rec.lock().unwrap().as_ref().is_some_and(|r| r.error.lock().unwrap().is_some());
            if broken { self.stop_rec(); }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
    pub fn save(&self) {
        self.dirty.store(false, Relaxed);
        let c = self.cfg.lock().unwrap().clone();
        if let Err(e) = store::write(&store::base().join("config.json"), &c) { self.say(format!("No se ha podido guardar la configuración: {e}")); }
    }
    pub fn close(&self) {
        self.stop_rec();
        self.save();
        self.quit.store(true, Relaxed);
    }

    pub fn update(&self, f: impl FnOnce(&mut Config)) {
        let mut g = self.cfg.lock().unwrap();
        let mut n = g.clone();
        f(&mut n);
        n.sanitize();
        if n == *g { return; }
        *g = n.clone();
        self.rev.fetch_add(1, Relaxed);
        self.dirty.store(true, Relaxed);
        // Con el candado puesto, para que dos cambios seguidos lleguen en orden.
        let _ = self.tx.lock().unwrap().send(Cmd::Config(Box::new(n)));
    }

    /// Cambia un valor por su ruta: ["strips","#3","gain"]. "#n" busca por id.
    pub fn set(&self, path: &[Value], val: Value) -> Result<(), String> {
        let mut root = serde_json::to_value(&*self.cfg.lock().unwrap()).map_err(|e| e.to_string())?;
        let mut at = &mut root;
        for k in path {
            let k = k.as_str().map(String::from).unwrap_or_else(|| k.to_string());
            at = match at {
                Value::Array(v) => {
                    let i = match k.strip_prefix('#') {
                        Some(id) => v.iter().position(|x| x["id"].to_string() == id),
                        None => k.parse().ok(),
                    };
                    i.and_then(|i| v.get_mut(i))
                }
                Value::Object(m) => m.get_mut(&k),
                _ => None,
            }.ok_or_else(|| format!("No existe {k}"))?;
        }
        if path.is_empty() { return Err("Falta la ruta".into()); }
        *at = val;
        let n: Config = serde_json::from_value(root).map_err(|e| e.to_string())?;
        self.update(|c| *c = n);
        Ok(())
    }

    pub fn action(&self, a: &str) -> Result<(), String> {
        let p: Vec<&str> = a.splitn(3, ':').collect();
        if p[0] == "rec" {
            let on = self.rec.lock().unwrap().is_some();
            return if on { self.stop_rec(); Ok(()) } else { self.start_rec() };
        }
        let id: u32 = p.get(1).and_then(|v| v.parse().ok()).ok_or("Falta el canal")?;
        let mut hit = false;
        self.update(|c| if let Some(s) = c.strips.iter_mut().find(|s| s.id == id) {
            hit = true;
            match (p[0], p.get(2)) {
                ("mute", _) => s.mute = !s.mute,
                ("solo", _) => s.solo = !s.solo,
                ("fx", _) => s.fx_on = !s.fx_on,
                ("voice", _) => { if s.voice.is_empty() { s.voice = voices::all()[0].name.into(); } s.voice_on = !s.voice_on }
                ("setvoice", Some(v)) => { s.voice_on = !(s.voice_on && s.voice == *v); s.voice = v.to_string(); }
                _ => hit = false,
            }
        });
        if hit { Ok(()) } else { Err(format!("Acción desconocida: {a}")) }
    }

    pub fn rec_root(&self) -> PathBuf {
        let d = self.cfg.lock().unwrap().rec_dir.clone();
        if d.trim().is_empty() { backend::music_dir().join("Mixer Zaza") } else { d.into() }
    }
    fn start_rec(&self) -> Result<(), String> {
        let mut g = self.rec.lock().unwrap();
        if g.is_some() { return Ok(()); }
        let c = self.cfg.lock().unwrap().clone();
        let mut taps: Vec<Option<Arc<Ring>>> = vec![None; N_BUS + 1];
        let mut tr = vec![];
        for (i, b) in c.buses.iter().enumerate().filter(|b| b.1.rec) {
            let r = Ring::new(SR * 10);
            taps[i] = Some(r.clone());
            tr.push((b.name.clone(), r));
        }
        if tr.is_empty() { return Err("Marca al menos un bus con GRABAR".into()); }
        if tr.len() > 1 {
            let r = Ring::new(SR * 10);
            taps[N_BUS] = Some(r.clone());
            tr.push(("Mezcla".into(), r));
        }
        let mut dir = self.rec_root().join(backend::now());
        for i in 2.. { if !dir.exists() { break; } dir = self.rec_root().join(format!("{} ({i})", backend::now())); }
        *g = Some(recorder::start(dir, tr)?);
        let _ = self.tx.lock().unwrap().send(Cmd::Taps(taps));
        backend::keep_awake(true);
        Ok(())
    }
    fn stop_rec(&self) {
        let r = self.rec.lock().unwrap().take();
        if let Some(r) = r {
            let _ = self.tx.lock().unwrap().send(Cmd::Taps(vec![None; N_BUS + 1]));
            std::thread::sleep(Duration::from_millis(20)); // el último bloque
            let (d, e) = r.finish();
            backend::keep_awake(false);
            self.say(e.unwrap_or_else(|| format!("Grabación guardada en {}", d.display())));
        }
    }

    pub fn state(&self) -> Value {
        let c = self.cfg.lock().unwrap().clone();
        let sup = self.sup.lock().unwrap();
        let st = |k| sup.status(k).map_or(json!({"s": "off"}), |s| json!({
            "s": if s.up.load(Relaxed) { "ok" } else { "mal" }, "m": *s.msg.lock().unwrap(),
            "r": s.restarts.load(Relaxed), "c": s.cuts.load(Relaxed)
        }));
        let m = &self.meters;
        let strips: Vec<Value> = m.strip.iter().filter(|x| x[0].load(Relaxed) != 0).map(|x| json!({
            "id": x[0].load(Relaxed), "pk": take(&x[1]), "gr": take(&x[2]), "ppm": f32::from_bits(x[3].load(Relaxed)),
            "ms": f32::from_bits(x[4].load(Relaxed)), "cuts": x[5].load(Relaxed), "st": st(Key::Strip(x[0].load(Relaxed)))
        })).collect();
        let port = |v: &Vec<std::sync::atomic::AtomicU32>, bus: bool| v.iter().enumerate().map(|(i, p)| json!({
            "pk": take(p), "st": st(if bus { Key::Bus(i) } else { Key::Out(i) })
        })).collect::<Vec<_>>();
        let (outs, buses) = (port(&m.out, false), port(&m.bus, true));
        drop(sup);
        let rec = self.rec.lock().unwrap().as_ref().map(|r| json!({"secs": r.frames.load(Relaxed) as f64 / SR as f64, "dir": r.dir}));
        let n = self.notice.lock().unwrap().clone();
        json!({"rev": self.rev.load(Relaxed), "strips": strips, "outs": outs, "buses": buses, "rec": rec, "remote": c.remote,
            "load": f32::from_bits(m.load.load(Relaxed)), "late": m.late.load(Relaxed), "blocks": m.blocks.load(Relaxed), "n": n.0, "notice": n.1})
    }
}

/// Reloj maestro: un bloque cada 5 ms, sin acumular error.
fn mix_loop(mut mx: Mixer, rx: Receiver<Cmd>, app: Arc<App>) {
    backend::realtime();
    let step = Duration::from_nanos(1_000_000_000 * BLOCK as u64 / SR as u64);
    let mut next = Instant::now();
    let mut load = 0.0f32;
    while !app.quit.load(Relaxed) {
        while let Ok(c) = rx.try_recv() { mx.command(c); }
        let t = Instant::now();
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| mx.block())).is_err() {
            // Ningún efecto puede tumbar el audio: se rehace la mezcla con la misma configuración.
            app.say("Un efecto ha fallado; se ha reiniciado la mezcla");
            let c = app.cfg.lock().unwrap().clone();
            mx.reset(c);
        }
        load += (t.elapsed().as_secs_f32() / step.as_secs_f32() - load) * 0.02;
        app.meters.load.store(load.to_bits(), Relaxed);
        next += step;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else if now - next > Duration::from_millis(250) {
            // El PC ha estado suspendido o congelado: se sigue desde ahora, sin ráfagas.
            app.meters.late.fetch_add(1, Relaxed);
            next = now;
        }
    }
}
