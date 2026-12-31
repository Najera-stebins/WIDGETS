//! Cola sin bloqueos entre dos relojes distintos y lector que los mantiene sincronizados.
//!
//! Cada dispositivo de audio tiene su propio cristal: "48.000 Hz" son 48.003 en uno y 47.998
//! en otro. Sin corregirlo, la cola se vacía o se llena poco a poco y aparecen cortes, o el
//! audio se va separando del vídeo. `DriftReader` mide cuánto hay en cola y ajusta la lectura
//! unas millonésimas para que el retardo se quede fijo.

use crate::{Fr, SR};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::*};
use std::sync::Arc;

pub struct Ring {
    buf: Box<[AtomicU64]>,
    head: AtomicUsize,
    tail: AtomicUsize,
    pub lost: AtomicUsize,
}

impl Ring {
    pub fn new(cap: usize) -> Arc<Ring> {
        let cap = cap.next_power_of_two();
        Arc::new(Ring {
            buf: (0..cap).map(|_| AtomicU64::new(0)).collect(),
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            lost: AtomicUsize::new(0),
        })
    }
    pub fn len(&self) -> usize {
        self.head.load(Acquire).wrapping_sub(self.tail.load(Acquire))
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Solo la llama el hilo productor. Lo que no cabe se descarta y se cuenta.
    pub fn push(&self, src: &[Fr]) {
        let head = self.head.load(Relaxed);
        let room = self.buf.len() - head.wrapping_sub(self.tail.load(Acquire));
        let n = src.len().min(room);
        let mask = self.buf.len() - 1;
        for (i, f) in src[..n].iter().enumerate() {
            let v = (f[0].to_bits() as u64) << 32 | f[1].to_bits() as u64;
            self.buf[head.wrapping_add(i) & mask].store(v, Relaxed);
        }
        self.head.store(head.wrapping_add(n), Release);
        if n < src.len() {
            self.lost.fetch_add(src.len() - n, Relaxed);
        }
    }
    /// Solo la llama el hilo consumidor.
    pub fn pop(&self) -> Option<Fr> {
        let tail = self.tail.load(Relaxed);
        if tail == self.head.load(Acquire) {
            return None;
        }
        let v = self.buf[tail & (self.buf.len() - 1)].load(Relaxed);
        self.tail.store(tail.wrapping_add(1), Release);
        Some([f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)])
    }
    /// Solo la llama el hilo consumidor.
    pub fn skip(&self, n: usize) {
        let n = n.min(self.len());
        self.tail.store(self.tail.load(Relaxed).wrapping_add(n), Release);
    }
}

const FADE: usize = 96; // 2 ms: evita el chasquido al cortar o reanudar

pub struct DriftReader {
    ring: Arc<Ring>,
    base: f64,
    pub target: f64,
    hist: [Fr; 4],
    pos: f64,
    playing: bool,
    gain: f32,
    fill: f64,
    integ: f64,
    pub ratio: f64,
    /// Fuentes que callan sin avisar (un programa en pausa): quedarse vacías no es un fallo.
    gappy: bool,
    pub underruns: u32,
    pub jumps: u32,
    recent: u32,
    since: usize,
    age: usize,
}

impl DriftReader {
    pub fn new(ring: Arc<Ring>, target: usize, gappy: bool) -> Self {
        let t = target as f64;
        DriftReader {
            ring, base: t, target: t, hist: [[0.0; 2]; 4], pos: 0.0, playing: false, gain: 0.0,
            fill: t, integ: 0.0, ratio: 1.0, gappy, underruns: 0, jumps: 0, recent: 0, since: 0, age: 0,
        }
    }
    pub fn ppm(&self) -> f32 {
        (self.integ * 1e6) as f32
    }
    pub fn fill_ms(&self) -> f32 {
        (self.fill / SR as f64 * 1000.0) as f32
    }
    pub fn set_base(&mut self, frames: usize) {
        if frames as f64 != self.base {
            self.base = frames as f64;
            self.target = self.base;
        }
    }

    pub fn read(&mut self, out: &mut [Fr]) {
        let avail = self.ring.len() as f64;
        let n = out.len();
        self.since += n;
        if self.since > SR * 10 {
            self.since = 0;
            self.recent = 0;
        }
        if !self.playing {
            if avail < self.target.max(n as f64 + 4.0) {
                out.fill([0.0; 2]);
                return;
            }
            // Arranca con el retardo exacto, sin arrastrar lo acumulado durante la parada.
            self.ring.skip((avail - self.target.max(n as f64 + 4.0)) as usize);
            self.fill = self.ring.len() as f64;
            self.pos = 0.0;
            self.hist = [[0.0; 2]; 4];
            self.gain = 0.0;
            self.playing = true;
        } else if avail > self.target * 2.0 + SR as f64 * 0.08 {
            // Tras un parón del sistema llega todo de golpe: se salta al presente.
            self.ring.skip((avail - self.target) as usize);
            self.fill = self.target;
            self.gain = 0.0;
            self.jumps += 1;
        }

        // Control PI sobre la cola filtrada; e en segundos. Los paquetes llegan de golpe, así que la
        // cola medida oscila aunque el retardo real no: rápido al principio para enganchar y
        // luego cuatro veces más lento para no perseguir esa oscilación.
        self.age += n;
        let (kp, ki) = if self.age < SR * 20 { (0.2, 0.01) } else { (0.05, 0.000625) };
        let dt = n as f64 / SR as f64;
        self.fill += (self.ring.len() as f64 - self.fill) * (dt / 1.0).min(1.0);
        let e = (self.fill - self.target) / SR as f64;
        self.integ = (self.integ + e * dt * ki).clamp(-0.003, 0.003);
        self.ratio = 1.0 + (e * kp + self.integ).clamp(-0.005, 0.005);

        for i in 0..n {
            while self.pos >= 1.0 {
                match self.ring.pop() {
                    Some(f) => {
                        self.hist = [self.hist[1], self.hist[2], self.hist[3], f];
                        self.pos -= 1.0;
                    }
                    None => {
                        self.starve(&mut out[i..]);
                        return;
                    }
                }
            }
            self.gain = (self.gain + 1.0 / FADE as f32).min(1.0);
            let t = self.pos as f32;
            for c in 0..2 {
                let [a, b, d, g] = [self.hist[0][c], self.hist[1][c], self.hist[2][c], self.hist[3][c]];
                // Hermite de 4 puntos
                let c1 = 0.5 * (d - a);
                let c2 = a - 2.5 * b + 2.0 * d - 0.5 * g;
                let c3 = 0.5 * (g - a) + 1.5 * (b - d);
                out[i][c] = (((c3 * t + c2) * t + c1) * t + b) * self.gain;
            }
            self.pos += self.ratio;
        }
    }

    fn starve(&mut self, rest: &mut [Fr]) {
        let last = self.hist[2];
        let g0 = self.gain;
        for (i, o) in rest.iter_mut().enumerate() {
            let g = (g0 - i as f32 / FADE as f32).max(0.0);
            *o = [last[0] * g, last[1] * g];
        }
        self.playing = false;
        if self.gappy {
            return;
        }
        self.underruns += 1;
        self.recent += 1;
        // Si el equipo no llega de forma repetida, se da más margen en vez de seguir cortando.
        if self.recent >= 3 {
            self.recent = 0;
            self.target = (self.target * 1.5).min(SR as f64 * 0.12);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Simula un dispositivo cuyo reloj va `ppm` más rápido, entregando paquetes de 10 ms.
    fn run(ppm: f64, secs: usize, pull: usize) -> (DriftReader, Vec<f32>, f64) {
        let ring = Ring::new(48_000);
        let mut r = DriftReader::new(ring.clone(), 1200, false);
        let mut out = vec![[0.0; 2]; pull];
        let (mut owed, mut phase, mut tail) = (0.0f64, 0.0f64, vec![]);
        let mut made = 0.0f64;
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let blocks = secs * SR / pull;
        for b in 0..blocks {
            owed += pull as f64 * (1.0 + ppm * 1e-6);
            made += pull as f64 * (1.0 + ppm * 1e-6);
            while owed >= 480.0 {
                owed -= 480.0;
                let pk: Vec<Fr> = (0..480).map(|_| {
                    phase = (phase + 440.0 / SR as f64) % 1.0;
                    let s = (phase * std::f64::consts::TAU).sin() as f32 * 0.5;
                    [s, s]
                }).collect();
                ring.push(&pk);
            }
            r.read(&mut out);
            if b > blocks / 2 {
                // Retardo real: lo que el dispositivo ha generado menos lo que ya se ha oído
                let real = made - ring.tail.load(Relaxed) as f64;
                lo = lo.min(real);
                hi = hi.max(real);
                if tail.len() < SR { tail.extend(out.iter().map(|f| f[0])); }
            }
        }
        (r, tail, hi - lo)
    }

    #[test]
    fn dos_horas_con_relojes_distintos_sin_desincronizar() {
        for ppm in [-300.0, -80.0, 0.0, 150.0, 300.0] {
            let (r, _, spread) = run(ppm, 7200, 240);
            assert_eq!(r.underruns, 0, "cortes con {ppm} ppm");
            assert_eq!(r.jumps, 0);
            eprintln!("{ppm} ppm: corrige {:.0}, retardo estable en ±{:.2} ms", r.ppm(), spread / 96.0);
            assert!((r.ppm() as f64 - ppm).abs() < 60.0, "corrige {} de {ppm}", r.ppm());
            assert!(spread < 192.0, "el retardo se movió {spread} muestras");
        }
    }

    #[test]
    fn la_correccion_no_ensucia_el_sonido() {
        let (_, t, _) = run(200.0, 120, 240);
        // Una senoidal pura cumple x[n+1]+x[n-1] = 2cos(w)x[n]; el resto es distorsión.
        let w = std::f32::consts::TAU * 440.0 * (1.0) / SR as f32;
        let k = 2.0 * w.cos();
        let res = t.windows(3).map(|v| (v[2] + v[0] - k * v[1]).powi(2)).sum::<f32>() / t.len() as f32;
        assert!(res.sqrt() < 2e-4, "residuo {}", res.sqrt());
    }

    #[test]
    fn se_recupera_de_un_paron_largo() {
        let ring = Ring::new(96_000);
        let mut r = DriftReader::new(ring.clone(), 1200, false);
        let mut out = vec![[0.0; 2]; 240];
        for _ in 0..400 { ring.push(&[[0.1; 2]; 240]); r.read(&mut out); }
        for _ in 0..200 { r.read(&mut out); } // el dispositivo se congela 1 s
        ring.push(&vec![[0.1; 2]; 48_000]); // y suelta todo de golpe
        for _ in 0..400 { ring.push(&[[0.1; 2]; 240]); r.read(&mut out); }
        assert!((r.fill - r.target).abs() < 480.0, "retardo {} objetivo {}", r.fill, r.target);
        assert!((out[0][0] - 0.1).abs() < 1e-3);
    }

    #[test]
    fn un_programa_en_pausa_no_cuenta_como_fallo() {
        let ring = Ring::new(48_000);
        let mut r = DriftReader::new(ring.clone(), 1200, true);
        let mut out = vec![[0.0; 2]; 240];
        for _ in 0..20 {
            for _ in 0..50 { ring.push(&[[0.1; 2]; 240]); r.read(&mut out); }
            for _ in 0..50 { r.read(&mut out); }
        }
        assert_eq!(r.underruns, 0);
        assert_eq!(r.target, 1200.0);
    }
}
