//! Dispositivos simulados para probar todo sin Windows. Las variables de entorno permiten
//! provocar averías: ZAZA_ROMPER=fichero hace que, mientras exista, los micrófonos fallen.
use crate::model::{Hotkey, Source};
use crate::{Fr, SR};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::Mutex;
use std::time::{Duration, Instant};

static VOL: Mutex<Vec<(String, f32, bool)>> = Mutex::new(vec![]);

pub fn scan() -> Value {
    let mut v = VOL.lock().unwrap();
    if v.is_empty() { *v = ["juego.exe", "Spotify.exe", "Discord.exe", "firefox.exe"].iter().map(|e| (e.to_string(), 0.8, false)).collect(); }
    json!({"duck": true, "ins": [{"id": "", "name": "Predeterminado de Windows"}, {"id": "mic1", "name": "Micrófono USB"}, {"id": "mic2", "name": "Micrófono de la webcam"}],
        "outs": [{"id": "", "name": "Predeterminado de Windows"}, {"id": "cascos", "name": "Cascos USB"}, {"id": "hdmi", "name": "Monitor HDMI"}, {"id": "cable", "name": "CABLE Input (VB-Audio Virtual Cable)"}],
        "apps": v.iter().map(|a| json!({"exe": a.0, "title": a.0.trim_end_matches(".exe"), "vol": a.1, "mute": a.2, "on": true})).collect::<Vec<_>>()
    })
}
pub fn set_app(exe: &str, vol: Option<f32>, mute: Option<bool>) -> Result<(), String> {
    let mut v = VOL.lock().unwrap();
    let a = v.iter_mut().find(|a| a.0 == exe).ok_or("Ese programa no está abierto")?;
    if let Some(x) = vol { a.1 = x; }
    if let Some(m) = mute { a.2 = m; }
    Ok(())
}
fn broken() -> bool { std::env::var_os("ZAZA_ROMPER").is_some_and(|p| std::path::Path::new(&p).exists()) }

pub fn capture(src: &Source, push: &mut dyn FnMut(&[Fr]), stop: &dyn Fn() -> bool, up: &dyn Fn()) -> Result<(), String> {
    let (f, amp, ppm) = match src {
        Source::Mic { .. } => (150.0, 0.25, 180e-6),
        Source::App { exe } if exe.contains("Spotify") => (330.0, 0.3, 0.0),
        Source::App { exe } if exe.contains("juego") => (90.0, 0.4, 0.0),
        Source::App { exe } => { if !scan()["apps"].as_array().unwrap().iter().any(|a| a["exe"] == *exe) { return Err(format!("Esperando a que abras {exe}")); } (520.0, 0.12, 0.0) }
        _ => (220.0, 0.2, 0.0),
    };
    let mic = matches!(src, Source::Mic { .. });
    if mic && broken() { return Err("Dispositivo desconectado".into()); }
    up();
    let (t0, mut sent) = (Instant::now(), 0u64);
    while !stop() {
        if mic && broken() { return Err("Dispositivo desconectado".into()); }
        let due = (t0.elapsed().as_secs_f64() * SR as f64 * (1.0 + ppm)) as u64;
        while sent + 480 <= due {
            let b: Vec<Fr> = (0..480).map(|i| {
                let t = (sent + i) as f64 / SR as f64;
                let env = (0.55 + 0.45 * (t * 2.1).sin()) * if mic && (t * 0.35).fract() > 0.7 { 0.0 } else { 1.0 };
                let s = (1..8).map(|h| (t * f * h as f64 * std::f64::consts::TAU).sin() / h as f64).sum::<f64>();
                [(s * amp * env * 0.6) as f32; 2]
            }).collect();
            push(&b);
            sent += 480;
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    Ok(())
}
pub fn render(_dev: &str, pull: &mut dyn FnMut(&mut [Fr]), stop: &dyn Fn() -> bool, up: &dyn Fn()) -> Result<(), String> {
    up();
    let (t0, mut got) = (Instant::now(), 0u64);
    let mut b = [[0.0; 2]; 480];
    while !stop() {
        while got + 480 <= (t0.elapsed().as_secs_f64() * SR as f64 * (1.0 - 90e-6)) as u64 { pull(&mut b); got += 480; }
        std::thread::sleep(Duration::from_millis(4));
    }
    Ok(())
}
pub fn realtime() {}
pub fn keep_awake(_: bool) {}
pub fn music_dir() -> PathBuf { crate::store::base().join("Música") }
pub fn open_calls() {}
pub fn now() -> String { crate::store::stamp(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64) }
pub fn open(_: &str) {}
pub fn hotkeys(rx: Receiver<Vec<Hotkey>>, _hit: impl Fn(&str), _bad: impl Fn(String)) { while rx.recv().is_ok() {} }
