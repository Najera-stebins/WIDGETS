//! Supervisor: mantiene vivo cada dispositivo. Si uno se desconecta, se bloquea o falla,
//! se reabre solo, y los demás ni se enteran.
use crate::backend;
use crate::drift::{DriftReader, Ring};
use crate::mixer::Cmd;
use crate::model::*;
use crate::store::log;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Status {
    pub up: AtomicBool,
    pub restarts: AtomicU32,
    pub cuts: AtomicU32,
    pub msg: Mutex<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Key { Strip(u32), Out(usize), Bus(usize) }

struct Stream { spec: String, stop: Arc<AtomicBool>, st: Arc<Status> }
impl Drop for Stream {
    fn drop(&mut self) { self.stop.store(true, Release); }
}

pub struct Supervisor { tx: Sender<Cmd>, run: HashMap<Key, Stream> }

impl Supervisor {
    pub fn new(tx: Sender<Cmd>) -> Self { Supervisor { tx, run: HashMap::new() } }
    pub fn status(&self, k: Key) -> Option<Arc<Status>> { self.run.get(&k).map(|s| s.st.clone()) }

    /// Deja abiertos exactamente los dispositivos que pide la configuración.
    pub fn sync(&mut self, c: &Config) {
        let mut want: HashMap<Key, (String, Source, String)> = HashMap::new();
        for s in &c.strips {
            let ok = match &s.src { Source::Nada => false, Source::App { exe } => !exe.is_empty(), _ => true };
            if ok { want.insert(Key::Strip(s.id), (format!("{:?}", s.src), s.src.clone(), String::new())); }
        }
        for (v, bus) in [(&c.outs, false), (&c.buses, true)] {
            for (i, p) in v.iter().enumerate() {
                if p.device != "-" {
                    let k = if bus { Key::Bus(i) } else { Key::Out(i) };
                    want.insert(k, (format!("{} {}", p.device, c.target()), Source::Nada, p.device.clone()));
                }
            }
        }
        let gone: Vec<Key> = self.run.iter().filter(|(k, s)| want.get(k).is_none_or(|w| w.0 != s.spec)).map(|(k, _)| *k).collect();
        for k in gone {
            self.run.remove(&k);
            let _ = self.tx.send(match k {
                Key::Strip(i) => Cmd::Source(i, None, false),
                Key::Out(i) => Cmd::OutSink(i, None),
                Key::Bus(i) => Cmd::BusSink(i, None),
            });
        }
        for (k, (spec, src, dev)) in want {
            if self.run.contains_key(&k) { continue; }
            let ring = Ring::new(48_000);
            let (stop, st) = (Arc::new(AtomicBool::new(false)), Arc::new(Status::default()));
            let _ = self.tx.send(match k {
                Key::Strip(i) => Cmd::Source(i, Some(ring.clone()), !matches!(src, Source::Mic { .. })),
                Key::Out(i) => Cmd::OutSink(i, Some(ring.clone())),
                Key::Bus(i) => Cmd::BusSink(i, Some(ring.clone())),
            });
            let (s2, st2, target) = (stop.clone(), st.clone(), c.target());
            let sp = std::thread::Builder::new().name(format!("{k:?}")).spawn(move || keep_alive(k, src, dev, ring, target, s2, st2));
            if let Err(e) = sp { *st.msg.lock().unwrap() = e.to_string(); }
            self.run.insert(k, Stream { spec, stop, st });
        }
    }
}

fn keep_alive(k: Key, src: Source, dev: String, ring: Arc<Ring>, target: usize, stop: Arc<AtomicBool>, st: Arc<Status>) {
    let mut wait = 250u64;
    let mut last = String::new();
    while !stop.load(Acquire) {
        let began = Instant::now();
        let up = || { st.up.store(true, Relaxed); st.msg.lock().unwrap().clear(); };
        let halt = || stop.load(Acquire);
        let r = catch_unwind(AssertUnwindSafe(|| {
            if let Key::Strip(_) = k {
                backend::capture(&src, &mut |f| ring.push(f), &halt, &up)
            } else {
                let mut rd = DriftReader::new(ring.clone(), target, false);
                backend::render(&dev, &mut |o| { rd.read(o); st.cuts.store(rd.underruns + rd.jumps, Relaxed); }, &halt, &up)
            }
        }));
        let was_up = st.up.swap(false, Relaxed);
        if stop.load(Acquire) { return; }
        let msg = match r { Ok(Ok(())) => "Reabriendo".into(), Ok(Err(e)) => e, Err(_) => "Fallo interno; reiniciando este dispositivo".into() };
        if was_up { st.restarts.fetch_add(1, Relaxed); }
        if msg != last || was_up { log(&format!("{k:?}: {msg}")); last = msg.clone(); }
        *st.msg.lock().unwrap() = msg;
        // Reintenta enseguida; si sigue sin estar, cada vez más despacio, hasta 2 s.
        wait = if began.elapsed() > Duration::from_secs(5) { 100 } else { (wait * 2).min(2000) };
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(wait) && !stop.load(Acquire) { std::thread::sleep(Duration::from_millis(50)); }
    }
}
