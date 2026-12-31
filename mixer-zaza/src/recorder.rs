//! Grabador multipista en WAV de 24 bits. Si el equipo se apaga a mitad, lo grabado se conserva:
//! la cabecera se actualiza cada segundo.
use crate::drift::Ring;
use crate::{Fr, SR};
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Un WAV no puede pasar de 4 GB: se continúa en otro fichero sin perder nada.
const MAX_BYTES: u64 = 3_900_000_000;

pub struct Wav { f: BufWriter<File>, bytes: u64 }
impl Wav {
    pub fn create(p: &Path) -> std::io::Result<Wav> {
        let mut w = Wav { f: BufWriter::with_capacity(1 << 16, File::create_new(p)?), bytes: 0 };
        w.header()?;
        Ok(w)
    }
    fn header(&mut self) -> std::io::Result<()> {
        let (n, sr) = (self.bytes as u32, SR as u32);
        let mut h = Vec::with_capacity(44);
        h.extend(b"RIFF");
        h.extend((36 + n).to_le_bytes());
        h.extend(b"WAVEfmt ");
        h.extend(16u32.to_le_bytes());
        h.extend(1u16.to_le_bytes());
        h.extend(2u16.to_le_bytes());
        h.extend(sr.to_le_bytes());
        h.extend((sr * 6).to_le_bytes());
        h.extend(6u16.to_le_bytes());
        h.extend(24u16.to_le_bytes());
        h.extend(b"data");
        h.extend(n.to_le_bytes());
        self.f.write_all(&h)
    }
    pub fn write(&mut self, x: &[Fr]) -> std::io::Result<()> {
        for f in x {
            for s in f {
                let v = (s.clamp(-1.0, 1.0) * 8_388_607.0) as i32;
                self.f.write_all(&v.to_le_bytes()[..3])?;
            }
        }
        self.bytes += x.len() as u64 * 6;
        Ok(())
    }
    pub fn sync(&mut self) -> std::io::Result<()> {
        self.f.seek(SeekFrom::Start(0))?;
        self.header()?;
        self.f.seek(SeekFrom::End(0))?;
        self.f.flush()
    }
}

pub struct Recording {
    stop: Arc<AtomicBool>,
    pub frames: Arc<AtomicU64>,
    pub error: Arc<Mutex<Option<String>>>,
    pub dir: PathBuf,
    th: Option<std::thread::JoinHandle<()>>,
}

pub fn file_safe(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let t = t.trim().to_string();
    if t.is_empty() { "pista".into() } else { t }
}

/// `tracks`: nombre y cola de cada pista. Todas empiezan en la misma muestra.
pub fn start(dir: PathBuf, tracks: Vec<(String, Arc<Ring>)>) -> Result<Recording, String> {
    std::fs::create_dir_all(&dir).map_err(|e| format!("No se puede crear {}: {e}", dir.display()))?;
    let path = |name: &str, part: u32| dir.join(if part == 1 { format!("{name}.wav") } else { format!("{name} (parte {part}).wav") });
    let mut ws = vec![];
    for (i, (n, r)) in tracks.iter().enumerate() {
        let n = format!("{} {}", i + 1, file_safe(n));
        let w = Wav::create(&path(&n, 1)).map_err(|e| format!("No se puede grabar en {}: {e}", dir.display()))?;
        ws.push((n, r.clone(), w));
    }
    let (stop, frames, error) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)), Arc::new(Mutex::new(None)));
    let (s, f, e, d) = (stop.clone(), frames.clone(), error.clone(), dir.clone());
    let th = std::thread::Builder::new().name("grabador".into()).spawn(move || {
        let mut part = 1;
        let mut buf: Vec<Fr> = vec![];
        let mut tick = 0;
        let mut work = || -> std::io::Result<()> {
            loop {
                let end = s.load(Acquire);
                // Todas las pistas avanzan lo mismo para que no se separen nunca.
                let n = ws.iter().map(|w| w.1.len()).min().unwrap_or(0);
                for (_, r, w) in &mut ws {
                    buf.clear();
                    buf.extend((0..n).map_while(|_| r.pop()));
                    w.write(&buf)?;
                }
                f.fetch_add(n as u64, Relaxed);
                tick += 1;
                if tick % 10 == 0 || end { for (_, _, w) in &mut ws { w.sync()?; } }
                if end { return Ok(()); }
                if ws.iter().any(|w| w.2.bytes > MAX_BYTES) {
                    part += 1;
                    for (n, _, w) in &mut ws { w.sync()?; *w = Wav::create(&d.join(format!("{n} (parte {part}).wav")))?; }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        };
        if let Err(x) = work() {
            *e.lock().unwrap() = Some(format!("La grabación se ha detenido: {x}"));
        }
    }).map_err(|e| e.to_string())?;
    Ok(Recording { stop, frames, error, dir, th: Some(th) })
}

impl Recording {
    pub fn finish(mut self) -> (PathBuf, Option<String>) {
        self.stop.store(true, Release);
        if let Some(t) = self.th.take() { let _ = t.join(); }
        let e = self.error.lock().unwrap().take();
        (self.dir.clone(), e)
    }
}
