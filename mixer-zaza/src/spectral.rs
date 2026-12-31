//! Cambio de tono y de formantes por separado (vocoder de fase), afinado automático,
//! voz robótica y susurro.
use crate::{Fr, SR};
use rustfft::{num_complex::Complex32 as C, Fft, FftPlanner};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

const N: usize = 2048;
const HOP: usize = N / 4;
const H: usize = N / 2;
pub const LATENCY: usize = N;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode { Normal, Robot, Whisper }

pub struct Spectral {
    fwd: Arc<dyn Fft<f32>>,
    inv: Arc<dyn Fft<f32>>,
    scratch: Vec<C>,
    win: Vec<f32>,
    input: Vec<f32>,
    ola: Vec<f32>,
    fifo: usize,
    out: [f32; HOP],
    last: Vec<f32>,
    sum: Vec<f32>,
    x: Vec<C>,
    env: Vec<f32>,
    cep: Vec<C>,
    mag: Vec<f32>,
    frq: Vec<f32>,
    seed: u32,
    pub pitch: f32,
    pub formant: f32,
    pub mode: Mode,
    /// (tónica 0-11, 0 cromática / 1 mayor / 2 menor, fuerza 0-1)
    pub tune: Option<(i32, i32, f32)>,
    tune_st: f32,
}

impl Spectral {
    pub fn new() -> Self {
        let mut pl = FftPlanner::new();
        let (fwd, inv) = (pl.plan_fft_forward(N), pl.plan_fft_inverse(N));
        let sl = fwd.get_inplace_scratch_len().max(inv.get_inplace_scratch_len());
        Spectral {
            fwd, inv, scratch: vec![C::default(); sl],
            win: (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f32 / N as f32).cos()).collect(),
            input: vec![0.0; N], ola: vec![0.0; N], fifo: 0, out: [0.0; HOP],
            last: vec![0.0; H + 1], sum: vec![0.0; H + 1], x: vec![C::default(); N],
            env: vec![1.0; H + 1], cep: vec![C::default(); N], mag: vec![0.0; H + 1],
            frq: vec![0.0; H + 1], seed: 1, pitch: 0.0, formant: 0.0, mode: Mode::Normal,
            tune: None, tune_st: 0.0,
        }
    }

    pub fn process(&mut self, b: &mut [Fr]) {
        for f in b {
            self.input[N - HOP + self.fifo] = (f[0] + f[1]) * 0.5;
            let y = self.out[self.fifo];
            *f = [y, y];
            self.fifo += 1;
            if self.fifo == HOP {
                self.fifo = 0;
                self.frame();
                self.input.copy_within(HOP.., 0);
            }
        }
    }

    fn frame(&mut self) {
        let mut st = self.pitch;
        if let Some((key, scale, force)) = self.tune {
            let goal = detect(&self.input).map_or(0.0, |f| snap(f, key, scale) * force);
            self.tune_st += (goal - self.tune_st) * 0.6;
            st += self.tune_st;
        }
        let ratio = 2f32.powf(st / 12.0);
        let fr = 2f32.powf(self.formant / 12.0);

        for i in 0..N {
            self.x[i] = C::new(self.input[i] * self.win[i], 0.0);
        }
        self.fwd.process_with_scratch(&mut self.x, &mut self.scratch);
        self.envelope();

        let expect = TAU * HOP as f32 / N as f32;
        self.mag.fill(0.0);
        self.frq.fill(0.0);
        for k in 0..=H {
            let (m, ph) = (self.x[k].norm(), self.x[k].arg());
            let mut d = ph - self.last[k] - k as f32 * expect;
            self.last[k] = ph;
            d -= TAU * (d / TAU).round();
            let f = k as f32 + d / expect; // frecuencia real, en bins
            let j = (k as f32 * ratio).round() as usize;
            if j <= H {
                self.mag[j] += m / self.env[k];
                self.frq[j] = f * ratio;
            }
        }
        for k in 0..=H {
            let src = k as f32 / fr;
            let i = src as usize;
            let e = if i < H { self.env[i] + (self.env[i + 1] - self.env[i]) * (src - i as f32) } else { 0.0 };
            let m = self.mag[k] * e;
            let ph = match self.mode {
                Mode::Normal => {
                    self.sum[k] = (self.sum[k] + self.frq[k] * expect) % TAU;
                    self.sum[k]
                }
                Mode::Robot => 0.0,
                Mode::Whisper => {
                    self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    (self.seed >> 8) as f32 / 16_777_216.0 * TAU
                }
            };
            self.x[k] = C::from_polar(m, ph);
        }
        self.x[0] = C::default();
        self.x[H] = C::default();
        for k in 1..H {
            self.x[N - k] = self.x[k].conj();
        }
        self.inv.process_with_scratch(&mut self.x, &mut self.scratch);
        // Hann² con solape de 4 suma 1,5
        let g = 1.0 / (N as f32 * 1.5);
        self.ola.copy_within(HOP.., 0);
        self.ola[N - HOP..].fill(0.0);
        for i in 0..N {
            self.ola[i] += self.x[i].re * self.win[i] * g;
        }
        self.out.copy_from_slice(&self.ola[..HOP]);
    }

    /// Envolvente del espectro (el timbre de la garganta) mediante cepstrum.
    fn envelope(&mut self) {
        for k in 0..=H {
            let v = C::new((self.x[k].norm() + 1e-5).ln(), 0.0);
            self.cep[k] = v;
            if k > 0 && k < H {
                self.cep[N - k] = v;
            }
        }
        self.inv.process_with_scratch(&mut self.cep, &mut self.scratch);
        const L: usize = 60;
        for i in 0..N {
            let q = i.min(N - i);
            let w = if q < L { 0.5 + 0.5 * (PI * q as f32 / L as f32).cos() } else { 0.0 };
            self.cep[i] *= w / N as f32;
        }
        self.fwd.process_with_scratch(&mut self.cep, &mut self.scratch);
        for k in 0..=H {
            self.env[k] = self.cep[k].re.exp();
        }
    }
}

/// Frecuencia de la voz (70-600 Hz) por autocorrelación normalizada, o nada si no hay tono claro.
pub fn detect(x: &[f32]) -> Option<f32> {
    let y: Vec<f32> = x.chunks_exact(2).map(|c| (c[0] + c[1]) * 0.5).collect();
    let sr = SR as f32 / 2.0;
    let w = 512;
    let max = (y.len() - w).min((sr / 70.0) as usize);
    let e0: f32 = y[..w].iter().map(|v| v * v).sum();
    if e0 < 1e-3 {
        return None;
    }
    let min = (sr / 600.0) as usize;
    let mut el: f32 = y[min - 1..min - 1 + w].iter().map(|v| v * v).sum();
    let mut c = vec![0.0f32; max + 1];
    for l in min..=max {
        el += y[l + w - 1].powi(2) - y[l - 1].powi(2);
        let s: f32 = y[..w].iter().zip(&y[l..l + w]).map(|(a, b)| a * b).sum();
        c[l] = s / (e0 * el.max(1e-9)).sqrt();
    }
    let best = c[min..=max].iter().cloned().fold(0.0, f32::max);
    if best < 0.8 {
        return None;
    }
    // El primer pico casi tan alto como el mejor evita elegir una octava por debajo.
    let l = (min + 1..max).find(|&l| c[l] > best * 0.93 && c[l] >= c[l - 1] && c[l] >= c[l + 1])?;
    let den = c[l - 1] - 2.0 * c[l] + c[l + 1];
    let off = if den.abs() > 1e-9 { 0.5 * (c[l - 1] - c[l + 1]) / den } else { 0.0 };
    Some(sr / (l as f32 + off))
}

/// Semitonos que faltan hasta la nota más cercana de la escala.
pub fn snap(f: f32, key: i32, scale: i32) -> f32 {
    let n = 69.0 + 12.0 * (f / 440.0).log2();
    let set: &[i32] = match scale {
        1 => &[0, 2, 4, 5, 7, 9, 11],
        2 => &[0, 2, 3, 5, 7, 8, 10],
        _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    };
    (n as i32 - 4..n as i32 + 6)
        .filter(|m| set.contains(&(m - key).rem_euclid(12)))
        .map(|m| m as f32 - n)
        .min_by(|a, b| a.abs().total_cmp(&b.abs()))
        .unwrap_or(0.0)
}
