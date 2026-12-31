//! Efectos. Todos reciben un bloque estéreo y lo modifican en el sitio.
use crate::model::Params;
use crate::spectral::{self, Mode, Spectral};
use crate::{db, to_db, Fr, BLOCK, SR};
use serde::Serialize;
use std::f32::consts::{PI, TAU};

const FS: f32 = SR as f32;

#[derive(Serialize)]
pub struct P { pub key: &'static str, pub label: &'static str, pub min: f32, pub max: f32, pub def: f32, pub unit: &'static str }
#[derive(Serialize)]
pub struct Spec { pub kind: &'static str, pub label: &'static str, pub group: &'static str, pub hint: &'static str, pub params: &'static [P] }

const fn p(key: &'static str, label: &'static str, min: f32, max: f32, def: f32, unit: &'static str) -> P {
    P { key, label, min, max, def, unit }
}
macro_rules! specs { ($($k:literal $l:literal $g:literal $h:literal [$($pk:literal $pl:literal $a:literal $b:literal $d:literal $u:literal),*];)*) => {
    pub const SPECS: &[Spec] = &[$(Spec { kind: $k, label: $l, group: $g, hint: $h, params: &[$(p($pk, $pl, $a, $b, $d, $u)),*] }),*];
} }

specs! {
    "ruido" "Reducción de ruido" "Práctico" "Quita ventiladores, teclado y ruido de fondo" ["mix" "Cantidad" 0.0 100.0 100.0 "%"];
    "puerta" "Puerta" "Práctico" "Silencia el canal cuando no hablas" ["thr" "Umbral" -80.0 0.0 -45.0 "dB", "hold" "Espera" 0.0 500.0 120.0 "ms", "rel" "Cierre" 10.0 1000.0 150.0 "ms"];
    "expansor" "Expansor" "Práctico" "Como la puerta, pero más suave" ["thr" "Umbral" -80.0 0.0 -40.0 "dB", "ratio" "Relación" 1.0 8.0 2.0 ":1", "rel" "Cierre" 10.0 1000.0 150.0 "ms"];
    "pasoalto" "Quitar graves" "Práctico" "Elimina golpes de mesa y retumbe" ["f" "Corte" 20.0 1000.0 80.0 "Hz"];
    "pasobajo" "Quitar agudos" "Práctico" "Suaviza siseos y chirridos" ["f" "Corte" 500.0 20000.0 12000.0 "Hz"];
    "zumbido" "Quitar zumbido" "Práctico" "Elimina el zumbido eléctrico y sus armónicos" ["f" "Red eléctrica" 50.0 60.0 50.0 "Hz"];
    "eq" "Ecualizador" "Práctico" "Cinco bandas" ["g1" "80 Hz" -15.0 15.0 0.0 "dB", "g2" "250 Hz" -15.0 15.0 0.0 "dB", "g3" "1 kHz" -15.0 15.0 0.0 "dB", "g4" "3,5 kHz" -15.0 15.0 0.0 "dB", "g5" "10 kHz" -15.0 15.0 0.0 "dB"];
    "deesser" "De-esser" "Práctico" "Suaviza las eses" ["f" "Frecuencia" 3000.0 10000.0 6500.0 "Hz", "thr" "Umbral" -60.0 0.0 -30.0 "dB", "range" "Máximo" 0.0 24.0 8.0 "dB"];
    "compresor" "Compresor" "Práctico" "Iguala gritos y susurros" ["thr" "Umbral" -60.0 0.0 -20.0 "dB", "ratio" "Relación" 1.0 20.0 3.0 ":1", "att" "Ataque" 0.1 100.0 8.0 "ms", "rel" "Cierre" 10.0 1000.0 120.0 "ms", "make" "Compensar" 0.0 24.0 3.0 "dB"];
    "autonivel" "Nivel automático" "Práctico" "Mantiene la voz siempre al mismo volumen" ["obj" "Objetivo" -40.0 -6.0 -20.0 "dB", "max" "Subida máxima" 0.0 30.0 12.0 "dB"];
    "saturador" "Saturador" "Práctico" "Calidez de cinta o válvulas" ["drive" "Fuerza" 0.0 24.0 6.0 "dB", "mix" "Mezcla" 0.0 100.0 50.0 "%"];
    "ancho" "Ancho estéreo" "Práctico" "De mono a muy abierto" ["w" "Ancho" 0.0 200.0 100.0 "%", "pan" "Balance" -100.0 100.0 0.0 ""];
    "limitador" "Limitador" "Práctico" "Impide que sature" ["ceil" "Techo" -24.0 0.0 -1.0 "dB", "rel" "Cierre" 5.0 500.0 80.0 "ms"];

    "tono" "Tono" "Creativo" "Voz más aguda o más grave" ["st" "Tono" -24.0 24.0 4.0 "st"];
    "formante" "Formantes" "Creativo" "Cambia el tamaño de la garganta, no la nota" ["st" "Formantes" -12.0 12.0 3.0 "st"];
    "autotune" "Autotune" "Creativo" "Afina a la nota más cercana" ["key" "Tónica (0=Do)" 0.0 11.0 0.0 "", "scale" "Escala: cromática, mayor, menor" 0.0 2.0 1.0 "", "force" "Fuerza" 0.0 100.0 100.0 "%"];
    "robot" "Robot" "Creativo" "Voz en una sola nota metálica" ["mix" "Mezcla" 0.0 100.0 100.0 "%"];
    "susurro" "Susurro" "Creativo" "Quita la voz y deja el aire" ["mix" "Mezcla" 0.0 100.0 100.0 "%"];
    "vocoder" "Vocoder" "Creativo" "La voz habla con un sintetizador" ["note" "Nota" 24.0 72.0 45.0 "", "chord" "Acorde: nota, quinta, mayor, menor" 0.0 3.0 1.0 "", "mix" "Mezcla" 0.0 100.0 100.0 "%"];
    "armonia" "Armonizador" "Creativo" "Añade dos voces a la tuya" ["a" "Voz 1" -12.0 12.0 4.0 "st", "b" "Voz 2" -12.0 12.0 7.0 "st", "mix" "Nivel" 0.0 100.0 50.0 "%"];
    "octava" "Subgrave" "Creativo" "Añade una octava por debajo" ["mix" "Nivel" 0.0 100.0 60.0 "%"];
    "duplicador" "Duplicador" "Creativo" "Como si hablaras dos veces" ["ms" "Separación" 5.0 60.0 22.0 "ms", "mix" "Nivel" 0.0 100.0 60.0 "%"];
    "anillo" "Modulador en anillo" "Creativo" "Sonido de androide clásico" ["f" "Frecuencia" 1.0 2000.0 60.0 "Hz", "mix" "Mezcla" 0.0 100.0 70.0 "%"];
    "desplazador" "Desplazador" "Creativo" "Mueve todas las frecuencias; suena alienígena" ["f" "Hercios" -1000.0 1000.0 80.0 "Hz", "mix" "Mezcla" 0.0 100.0 80.0 "%"];
    "coro" "Chorus" "Creativo" "Engorda el sonido" ["f" "Velocidad" 0.05 5.0 0.8 "Hz", "depth" "Profundidad" 0.0 100.0 40.0 "%", "mix" "Mezcla" 0.0 100.0 50.0 "%"];
    "flanger" "Flanger" "Creativo" "Barrido metálico" ["f" "Velocidad" 0.05 5.0 0.3 "Hz", "fb" "Realimentación" 0.0 95.0 60.0 "%", "mix" "Mezcla" 0.0 100.0 50.0 "%"];
    "phaser" "Phaser" "Creativo" "Barrido suave" ["f" "Velocidad" 0.05 5.0 0.5 "Hz", "fb" "Realimentación" 0.0 90.0 40.0 "%", "mix" "Mezcla" 0.0 100.0 50.0 "%"];
    "tremolo" "Trémolo" "Creativo" "El volumen late" ["f" "Velocidad" 0.1 20.0 5.0 "Hz", "depth" "Profundidad" 0.0 100.0 60.0 "%"];
    "vibrato" "Vibrato" "Creativo" "El tono tiembla" ["f" "Velocidad" 0.1 12.0 5.0 "Hz", "depth" "Profundidad" 0.0 100.0 30.0 "%"];
    "autopan" "Paneo automático" "Creativo" "Va de un oído al otro" ["f" "Velocidad" 0.05 10.0 0.5 "Hz", "depth" "Profundidad" 0.0 100.0 80.0 "%"];
    "eco" "Eco" "Creativo" "Repeticiones" ["ms" "Tiempo" 20.0 1500.0 320.0 "ms", "fb" "Repeticiones" 0.0 95.0 35.0 "%", "mix" "Mezcla" 0.0 100.0 30.0 "%"];
    "pingpong" "Eco ping-pong" "Creativo" "Repeticiones alternando oídos" ["ms" "Tiempo" 20.0 1000.0 280.0 "ms", "fb" "Repeticiones" 0.0 95.0 45.0 "%", "mix" "Mezcla" 0.0 100.0 35.0 "%"];
    "reverb" "Reverberación" "Creativo" "De una habitación a una catedral" ["size" "Tamaño" 0.0 100.0 60.0 "%", "damp" "Calidez" 0.0 100.0 40.0 "%", "mix" "Mezcla" 0.0 100.0 25.0 "%"];
    "bits" "Reductor de bits" "Creativo" "Consola antigua" ["bits" "Bits" 2.0 16.0 6.0 "", "div" "Reducir muestreo" 1.0 40.0 8.0 "x", "mix" "Mezcla" 0.0 100.0 100.0 "%"];
    "distorsion" "Distorsión" "Creativo" "Agresiva" ["drive" "Fuerza" 0.0 48.0 24.0 "dB", "tone" "Brillo" 500.0 12000.0 5000.0 "Hz", "mix" "Mezcla" 0.0 100.0 80.0 "%"];
    "radio" "Radio y teléfono" "Creativo" "Estrecha el sonido y lo ensucia" ["lo" "Desde" 100.0 1500.0 400.0 "Hz", "hi" "Hasta" 1500.0 8000.0 3200.0 "Hz", "dirt" "Suciedad" 0.0 100.0 40.0 "%"];
    "wah" "Auto-wah" "Creativo" "El filtro sigue a tu voz" ["sens" "Sensibilidad" 0.0 100.0 60.0 "%", "mix" "Mezcla" 0.0 100.0 80.0 "%"];
    "ducking" "Bajar cuando alguien habla" "Creativo" "Baja este canal mientras suena otro" ["src" "Canal que manda" 1.0 16.0 1.0 "canal", "thr" "Umbral" -60.0 0.0 -38.0 "dB", "range" "Cuánto baja" 0.0 40.0 14.0 "dB", "rel" "Vuelta" 50.0 2000.0 500.0 "ms"];
    "eqducking" "Hueco para la voz" "Creativo" "Baja solo los medios mientras suena otro canal" ["src" "Canal que manda" 1.0 16.0 1.0 "canal", "thr" "Umbral" -60.0 0.0 -38.0 "dB", "range" "Cuánto baja" 0.0 24.0 9.0 "dB", "f" "Centro" 500.0 5000.0 2000.0 "Hz"];
}

pub fn spec(kind: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.kind == kind)
}

pub trait Fx: Send {
    fn set(&mut self, p: &Params);
    /// `sc`: señal del canal que manda, si el efecto la usa.
    fn run(&mut self, b: &mut [Fr], sc: Option<&[Fr]>);
    fn latency(&self) -> usize { 0 }
    /// Reducción de volumen actual en dB, para el medidor.
    fn gr(&self) -> f32 { 0.0 }
}

// ---------- piezas ----------

#[derive(Clone, Copy, Default)]
struct Bq { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z: [[f32; 2]; 2] }
impl Bq {
    fn coef(&mut self, b: [f32; 3], a: [f32; 3]) {
        (self.b0, self.b1, self.b2, self.a1, self.a2) = (b[0] / a[0], b[1] / a[0], b[2] / a[0], a[1] / a[0], a[2] / a[0]);
    }
    fn w(f: f32, q: f32) -> (f32, f32) {
        let w = TAU * f.clamp(10.0, FS * 0.45) / FS;
        (w.cos(), w.sin() / (2.0 * q))
    }
    fn hp(&mut self, f: f32, q: f32) {
        let (c, a) = Self::w(f, q);
        self.coef([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + a, -2.0 * c, 1.0 - a]);
    }
    fn lp(&mut self, f: f32, q: f32) {
        let (c, a) = Self::w(f, q);
        self.coef([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + a, -2.0 * c, 1.0 - a]);
    }
    fn bp(&mut self, f: f32, q: f32) {
        let (c, a) = Self::w(f, q);
        self.coef([a, 0.0, -a], [1.0 + a, -2.0 * c, 1.0 - a]);
    }
    fn notch(&mut self, f: f32, q: f32) {
        let (c, a) = Self::w(f, q);
        self.coef([1.0, -2.0 * c, 1.0], [1.0 + a, -2.0 * c, 1.0 - a]);
    }
    fn peak(&mut self, f: f32, q: f32, g: f32) {
        let ((c, a), k) = (Self::w(f, q), 10f32.powf(g / 40.0));
        self.coef([1.0 + a * k, -2.0 * c, 1.0 - a * k], [1.0 + a / k, -2.0 * c, 1.0 - a / k]);
    }
    fn shelf(&mut self, f: f32, g: f32, high: bool) {
        let ((c, al), a) = (Self::w(f, 0.707), 10f32.powf(g / 40.0));
        let (s, c) = (2.0 * a.sqrt() * al, if high { -c } else { c });
        let k = if high { -1.0 } else { 1.0 };
        self.coef(
            [a * ((a + 1.0) - (a - 1.0) * c + s), k * 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - s)],
            [(a + 1.0) + (a - 1.0) * c + s, k * -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - s],
        );
    }
    #[inline]
    fn go(&mut self, x: f32, c: usize) -> f32 {
        let y = self.b0 * x + self.z[c][0];
        self.z[c][0] = self.b1 * x - self.a1 * y + self.z[c][1];
        self.z[c][1] = self.b2 * x - self.a2 * y;
        y
    }
    #[inline]
    fn st(&mut self, f: Fr) -> Fr { [self.go(f[0], 0), self.go(f[1], 1)] }
}

struct Line { b: Vec<Fr>, i: usize }
impl Line {
    fn new(ms: f32) -> Self { Line { b: vec![[0.0; 2]; (ms * 48.0) as usize + 8], i: 0 } }
    fn put(&mut self, f: Fr) { self.i = (self.i + 1) % self.b.len(); self.b[self.i] = f; }
    /// Muestra de hace `d` posiciones (0 = la última).
    fn at(&self, d: f32, c: usize) -> f32 {
        let (l, k) = (self.b.len(), d as usize);
        let (a, b) = (self.b[(self.i + l - k % l) % l][c], self.b[(self.i + l - (k + 1) % l) % l][c]);
        a + (b - a) * (d - k as f32)
    }
}

fn mix(d: Fr, w: Fr, m: f32) -> Fr { [d[0] + (w[0] - d[0]) * m, d[1] + (w[1] - d[1]) * m] }
fn peak(f: Fr) -> f32 { f[0].abs().max(f[1].abs()) }
fn tc(ms: f32) -> f32 { 1.0 - (-1.0 / (ms.max(0.02) * 48.0)).exp() }
fn soft(x: f32) -> f32 { x.tanh() }
struct Lfo(f32);
impl Lfo { fn next(&mut self, f: f32) -> f32 { self.0 = (self.0 + f / FS).fract(); (self.0 * TAU).sin() } }

macro_rules! g { ($p:ident $k:literal) => { $p.get($k).copied().unwrap_or(0.0) } }

// ---------- dinámica ----------

/// Puerta, expansor, compresor, limitador, ducking: una ganancia que sigue a un detector.
enum Dyn { Gate, Exp, Comp, Limit, Duck }
struct Dynamics { k: Dyn, thr: f32, ratio: f32, att: f32, rel: f32, make: f32, range: f32, hold: usize, cnt: usize, env: f32, g: f32, look: Line, need: std::collections::VecDeque<f32> }
impl Dynamics {
    fn new(k: Dyn) -> Self {
        let g = if matches!(k, Dyn::Gate) { -80.0 } else { 0.0 };
        Dynamics { k, thr: 0.0, ratio: 1.0, att: 1.0, rel: 0.01, make: 1.0, range: 0.0, hold: 0, cnt: 0, env: 0.0, g, look: Line::new(3.0), need: Default::default() }
    }
}
const LOOK: usize = 96;
impl Fx for Dynamics {
    fn set(&mut self, p: &Params) {
        self.thr = g!(p "thr");
        self.ratio = g!(p "ratio").max(1.0);
        self.att = tc(match self.k { Dyn::Comp => g!(p "att"), Dyn::Duck => 25.0, _ => 1.5 });
        self.rel = tc(g!(p "rel"));
        self.make = db(g!(p "make").max(-59.0));
        self.range = g!(p "range");
        self.hold = (g!(p "hold") * 48.0) as usize;
        if let Dyn::Limit = self.k { self.thr = g!(p "ceil"); }
    }
    fn latency(&self) -> usize { if let Dyn::Limit = self.k { LOOK } else { 0 } }
    fn gr(&self) -> f32 { -self.g }
    fn run(&mut self, b: &mut [Fr], sc: Option<&[Fr]>) {
        if let Dyn::Limit = self.k {
            let ceil = db(self.thr);
            for f in b {
                // Mira 2 ms por delante: la ganancia ya ha bajado cuando llega el pico.
                self.look.put(*f);
                self.need.push_back((ceil / peak(*f).max(1e-9)).min(1.0));
                if self.need.len() > LOOK + 1 { self.need.pop_front(); }
                let lo = self.need.iter().cloned().fold(1.0, f32::min);
                let cur = db(self.g.max(-59.0));
                let n = if lo < cur { (cur - (1.0 - lo) / 24.0).max(lo) } else { cur + (lo - cur) * self.rel };
                self.g = to_db(n);
                *f = [(self.look.at(LOOK as f32, 0) * n).clamp(-ceil, ceil), (self.look.at(LOOK as f32, 1) * n).clamp(-ceil, ceil)];
            }
            return;
        }
        for (i, f) in b.iter_mut().enumerate() {
            let x = match (&self.k, sc) { (Dyn::Duck, Some(s)) => peak(s[i]), (Dyn::Duck, None) => 0.0, _ => peak(*f) };
            self.env = if x > self.env { self.env + (x - self.env) * 0.3 } else { self.env * 0.9992 };
            let l = to_db(self.env);
            let want = match self.k {
                Dyn::Gate => {
                    if l > self.thr { self.cnt = self.hold; }
                    // Histéresis de 4 dB para que no parpadee en el límite
                    if l > self.thr || self.cnt > 0 || (self.g > -6.0 && l > self.thr - 4.0) { self.cnt = self.cnt.saturating_sub(1); 0.0 } else { -80.0 }
                }
                Dyn::Exp => ((l - self.thr).min(0.0) * (self.ratio - 1.0)).max(-60.0),
                Dyn::Comp => {
                    // Codo suave de 6 dB
                    let o = l - self.thr;
                    let o = if o <= -3.0 { 0.0 } else if o < 3.0 { (o + 3.0).powi(2) / 12.0 } else { o };
                    -o * (1.0 - 1.0 / self.ratio)
                }
                _ => if l > self.thr { -self.range } else { 0.0 },
            };
            // En puerta y expansor abrir es el ataque; en los demás lo es bajar.
            let opening = want > self.g;
            let fast = if matches!(self.k, Dyn::Gate | Dyn::Exp) { opening } else { !opening };
            self.g += (want - self.g) * if fast { self.att } else { self.rel };
            let m = if self.g < -75.0 { 0.0 } else { 10f32.powf(self.g / 20.0) } * if let Dyn::Comp = self.k { self.make } else { 1.0 };
            *f = [f[0] * m, f[1] * m];
        }
    }
}

/// Baja una banda: de-esser (se escucha a sí mismo) o hueco para la voz (escucha a otro canal).
struct BandDuck { side: bool, det: Bq, eq: Bq, f: f32, thr: f32, range: f32, env: f32, g: f32 }
impl Fx for BandDuck {
    fn set(&mut self, p: &Params) {
        (self.f, self.thr, self.range) = (g!(p "f"), g!(p "thr"), g!(p "range"));
        self.det.bp(self.f, 1.0);
    }
    fn gr(&self) -> f32 { -self.g }
    fn run(&mut self, b: &mut [Fr], sc: Option<&[Fr]>) {
        for (i, f) in b.iter_mut().enumerate() {
            let x = if self.side { sc.map_or(0.0, |s| peak(s[i])) } else { peak(self.det.st(*f)) };
            self.env = if x > self.env { self.env + (x - self.env) * 0.2 } else { self.env * 0.999 };
            if i % 16 == 0 {
                let o = to_db(self.env) - self.thr;
                let w = if self.side { if o > 0.0 { -self.range } else { 0.0 } } else { -(o.max(0.0) * 0.8).min(self.range) };
                self.g += (w - self.g) * if w < self.g { 0.12 } else if self.side { 0.004 } else { 0.03 };
                self.eq.peak(self.f, if self.side { 0.6 } else { 1.2 }, self.g);
            }
            *f = self.eq.st(*f);
        }
    }
}

struct Level { obj: f32, max: f32, env: f32, g: f32 }
impl Fx for Level {
    fn set(&mut self, p: &Params) { (self.obj, self.max) = (g!(p "obj"), g!(p "max")); }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            let x = (f[0] * f[0] + f[1] * f[1]) * 0.5;
            self.env += (x - self.env) * tc(300.0);
            let l = 10.0 * self.env.max(1e-10).log10();
            // En silencio no sube: amplificaría el ruido de la habitación.
            if l > -55.0 { self.g += ((self.obj - l).clamp(-24.0, self.max) - self.g) * tc(400.0); }
            let m = 10f32.powf(self.g / 20.0);
            *f = [soft(f[0] * m * 0.8) / 0.8, soft(f[1] * m * 0.8) / 0.8];
        }
    }
}

// ---------- filtros ----------

#[derive(Default)]
struct Filters { k: u8, f: Vec<Bq> }
impl Fx for Filters {
    fn set(&mut self, p: &Params) {
        let n = [2, 2, 6, 5][self.k as usize];
        self.f.resize(n, Bq::default());
        let f = g!(p "f");
        match self.k {
            0 => { self.f[0].hp(f, 0.541); self.f[1].hp(f, 1.307); }
            1 => { self.f[0].lp(f, 0.541); self.f[1].lp(f, 1.307); }
            2 => for (i, b) in self.f.iter_mut().enumerate() { b.notch(f * (i + 1) as f32, 18.0); },
            _ => {
                self.f[0].shelf(80.0, g!(p "g1"), false);
                self.f[1].peak(250.0, 0.9, g!(p "g2"));
                self.f[2].peak(1000.0, 0.9, g!(p "g3"));
                self.f[3].peak(3500.0, 0.9, g!(p "g4"));
                self.f[4].shelf(10_000.0, g!(p "g5"), true);
            }
        }
    }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for q in &mut self.f { for f in b.iter_mut() { *f = q.st(*f); } }
    }
}

struct Denoise { st: [Box<nnnoiseless::DenoiseState<'static>>; 2], i: [[f32; 480]; 2], o: [[f32; 480]; 2], n: usize, dry: Line, mix: f32 }
impl Fx for Denoise {
    fn set(&mut self, p: &Params) { self.mix = g!(p "mix") / 100.0; }
    fn latency(&self) -> usize { 960 }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            self.dry.put(*f);
            let mut w = [0.0; 2];
            for c in 0..2 {
                self.i[c][self.n] = f[c] * 32767.0;
                w[c] = self.o[c][self.n] / 32767.0;
            }
            // La red añade otro bloque de 480 muestras a la cola de entrada.
            *f = mix([self.dry.at(960.0, 0), self.dry.at(960.0, 1)], w, self.mix);
            self.n += 1;
            if self.n == 480 {
                self.n = 0;
                self.st[0].process_frame(&mut self.o[0], &self.i[0]);
                // Un micrófono llega igual por los dos lados: no se calcula dos veces.
                if self.i[0] == self.i[1] { self.o[1] = self.o[0]; } else { self.st[1].process_frame(&mut self.o[1], &self.i[1]); }
            }
        }
    }
}

// ---------- voz ----------

struct Voice { s: Spectral, k: u8, mix: f32, dry: Line }
impl Fx for Voice {
    fn set(&mut self, p: &Params) {
        self.mix = 1.0;
        match self.k {
            0 => self.s.pitch = g!(p "st"),
            1 => self.s.formant = g!(p "st"),
            2 => self.s.tune = Some((g!(p "key").round() as i32, g!(p "scale").round() as i32, g!(p "force") / 100.0)),
            k => {
                self.s.mode = if k == 3 { Mode::Robot } else { Mode::Whisper };
                self.mix = g!(p "mix") / 100.0;
            }
        }
    }
    fn latency(&self) -> usize { spectral::LATENCY }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        if self.mix >= 1.0 { return self.s.process(b); }
        let mut d = [[0.0; 2]; BLOCK];
        for (o, f) in d.iter_mut().zip(b.iter()) {
            self.dry.put(*f);
            *o = [self.dry.at(spectral::LATENCY as f32, 0), self.dry.at(spectral::LATENCY as f32, 1)];
        }
        self.s.process(b);
        for (f, d) in b.iter_mut().zip(d) { *f = mix(d, *f, self.mix); }
    }
}

/// Voces añadidas a la original: armonizador y subgrave.
struct Extra { v: Vec<Spectral>, dry: Line, mix: f32, oct: bool }
impl Fx for Extra {
    fn set(&mut self, p: &Params) {
        self.mix = g!(p "mix") / 100.0;
        if self.oct { self.v[0].pitch = -12.0; } else { self.v[0].pitch = g!(p "a"); self.v[1].pitch = g!(p "b"); }
    }
    fn latency(&self) -> usize { spectral::LATENCY }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        let mut acc = [[0.0f32; 2]; BLOCK];
        for (i, v) in self.v.iter_mut().enumerate() {
            let mut t = [[0.0; 2]; BLOCK];
            t[..b.len()].copy_from_slice(b);
            v.process(&mut t[..b.len()]);
            for (a, t) in acc.iter_mut().zip(t) {
                a[0] += t[0] * if i == 0 { 1.0 } else { 0.6 };
                a[1] += t[1] * if i == 0 && !self.oct { 0.6 } else { 1.0 };
            }
        }
        for (f, a) in b.iter_mut().zip(acc) {
            self.dry.put(*f);
            for c in 0..2 { f[c] = self.dry.at(spectral::LATENCY as f32, c) + a[c] * self.mix; }
        }
    }
}

struct Vocoder { a: Vec<Bq>, s: Vec<Bq>, e: [f32; 20], ph: [f32; 3], f: [f32; 3], mix: f32, seed: u32 }
impl Fx for Vocoder {
    fn set(&mut self, p: &Params) {
        self.mix = g!(p "mix") / 100.0;
        let add = [[0.0, 12.0, 0.1], [0.0, 7.0, 12.0], [0.0, 4.0, 7.0], [0.0, 3.0, 7.0]][g!(p "chord").round().clamp(0.0, 3.0) as usize];
        for i in 0..3 { self.f[i] = 440.0 * 2f32.powf((g!(p "note").round() + add[i] - 69.0) / 12.0); }
        self.a.resize(20, Bq::default());
        self.s.resize(20, Bq::default());
        for i in 0..20 {
            let f = 110.0 * (8000f32 / 110.0).powf(i as f32 / 19.0);
            self.a[i].bp(f, 5.0);
            self.s[i].bp(f, 5.0);
        }
    }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            let x = (f[0] + f[1]) * 0.5;
            let mut car = 0.0;
            for i in 0..3 { self.ph[i] = (self.ph[i] + self.f[i] / FS).fract(); car += self.ph[i] * 2.0 - 1.0; }
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            car = car * 0.33 + (self.seed as f32 / u32::MAX as f32 - 0.5) * 0.25;
            let mut y = 0.0;
            for i in 0..20 {
                let m = self.a[i].go(x, 0).abs();
                self.e[i] += (m - self.e[i]) * if m > self.e[i] { 0.02 } else { 0.002 };
                y += self.s[i].go(car, 0) * self.e[i];
            }
            *f = mix(*f, [soft(y * 9.0); 2], self.mix);
        }
    }
}

// ---------- modulación y retardos ----------

/// Chorus, flanger, vibrato y duplicador: lecturas móviles de una línea de retardo.
struct ModDelay { k: u8, l: Line, lfo: Lfo, f: f32, depth: f32, fb: f32, mix: f32, ms: f32, last: Fr }
impl Fx for ModDelay {
    fn set(&mut self, p: &Params) {
        (self.f, self.depth, self.fb, self.mix, self.ms) = (g!(p "f"), g!(p "depth") / 100.0, g!(p "fb") / 100.0, g!(p "mix") / 100.0, g!(p "ms"));
    }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            let s = self.lfo.next(if self.k == 3 { 0.4 } else { self.f });
            let q = (self.lfo.0 * TAU).cos();
            self.l.put([f[0] + self.last[0] * self.fb, f[1] + self.last[1] * self.fb]);
            let (a, c, m) = match self.k {
                0 => (15.0 + 7.0 * self.depth * s, 15.0 + 7.0 * self.depth * q, self.mix),
                1 => (3.0 + 2.6 * s, 3.0 + 2.6 * q, self.mix),
                2 => (4.0 + 3.0 * self.depth * s, 4.0 + 3.0 * self.depth * s, 1.0),
                _ => (self.ms + 0.8 * s, self.ms * 1.35 + 0.8 * q, 0.0),
            };
            let w = [self.l.at(a * 48.0, 0), self.l.at(c * 48.0, 1)];
            if self.k == 1 { self.last = w; }
            *f = if self.k == 3 { [f[0] + w[0] * self.mix, f[1] + w[1] * self.mix] } else { mix(*f, w, m) };
        }
    }
}

struct Phaser { z: [[f32; 2]; 6], lfo: Lfo, f: f32, fb: f32, mix: f32, last: Fr }
impl Fx for Phaser {
    fn set(&mut self, p: &Params) { (self.f, self.fb, self.mix) = (g!(p "f"), g!(p "fb") / 100.0, g!(p "mix") / 100.0); }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            let t = (PI * 300.0 * 8f32.powf(self.lfo.next(self.f) * 0.5 + 0.5) / FS).tan();
            let a = (t - 1.0) / (t + 1.0);
            let mut w = [0.0; 2];
            for c in 0..2 {
                let mut x = f[c] + self.last[c] * self.fb;
                for z in &mut self.z { let y = a * x + z[c]; z[c] = x - a * y; x = y; }
                w[c] = x;
            }
            self.last = w;
            *f = mix(*f, w, self.mix);
        }
    }
}

struct Echo { pp: bool, l: Line, d: f32, cur: f32, fb: f32, mix: f32, lp: Bq }
impl Fx for Echo {
    fn set(&mut self, p: &Params) {
        (self.d, self.fb, self.mix) = (g!(p "ms") * 48.0, g!(p "fb") / 100.0, g!(p "mix") / 100.0);
        if self.cur == 0.0 { self.cur = self.d; }
        self.lp.lp(6000.0, 0.707);
    }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            self.cur += (self.d - self.cur) * 0.0004;
            let e = self.lp.st([self.l.at(self.cur, 0), self.l.at(self.cur, 1)]);
            let m = (f[0] + f[1]) * 0.5;
            self.l.put(if self.pp { [m + e[1] * self.fb, e[0] * self.fb] } else { [f[0] + e[0] * self.fb, f[1] + e[1] * self.fb] });
            *f = [f[0] + e[0] * self.mix, f[1] + e[1] * self.mix];
        }
    }
}

struct Reverb { comb: Vec<(Vec<f32>, usize, f32)>, ap: Vec<(Vec<f32>, usize)>, fb: f32, damp: f32, mix: f32 }
impl Reverb {
    fn new() -> Self {
        let (mut comb, mut ap) = (vec![], vec![]);
        for c in 0..2 {
            for n in [1214, 1293, 1390, 1476, 1548, 1623, 1695, 1760] { comb.push((vec![0.0; n + c * 25], 0, 0.0)); }
            for n in [605, 480, 371, 245] { ap.push((vec![0.0; n + c * 25], 0)); }
        }
        Reverb { comb, ap, fb: 0.8, damp: 0.3, mix: 0.2 }
    }
}
impl Fx for Reverb {
    fn set(&mut self, p: &Params) {
        self.fb = 0.7 + 0.28 * g!(p "size") / 100.0;
        self.damp = g!(p "damp") / 100.0 * 0.7;
        self.mix = g!(p "mix") / 100.0;
    }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        for f in b {
            let x = (f[0] + f[1]) * 0.03;
            let mut w = [0.0; 2];
            for c in 0..2 {
                for (d, i, lp) in &mut self.comb[c * 8..c * 8 + 8] {
                    let y = d[*i];
                    *lp = y * (1.0 - self.damp) + *lp * self.damp;
                    d[*i] = x + *lp * self.fb + 1e-20;
                    *i = (*i + 1) % d.len();
                    w[c] += y;
                }
                for (d, i) in &mut self.ap[c * 4..c * 4 + 4] {
                    let y = d[*i];
                    d[*i] = w[c] + y * 0.5;
                    w[c] = y - w[c];
                    *i = (*i + 1) % d.len();
                }
            }
            *f = mix(*f, w, self.mix);
        }
    }
}

// ---------- efectos sencillos, muestra a muestra ----------

struct Simple { k: &'static str, a: f32, b: f32, mix: f32, lfo: Lfo, q: [Bq; 4], env: f32, hold: Fr, n: f32, hil: [[f32; 4]; 8], z1: f32 }
impl Fx for Simple {
    fn set(&mut self, p: &Params) {
        self.mix = if p.contains_key("mix") { g!(p "mix") / 100.0 } else { 1.0 };
        (self.a, self.b) = match self.k {
            "saturador" => (db(g!(p "drive")), 0.0),
            "distorsion" => { self.q[0].lp(g!(p "tone"), 0.707); self.q[1].hp(120.0, 0.707); (db(g!(p "drive")), 0.0) }
            "ancho" => (g!(p "w") / 100.0, g!(p "pan") / 100.0),
            "anillo" | "desplazador" => (g!(p "f"), 0.0),
            "tremolo" | "autopan" => (g!(p "f"), g!(p "depth") / 100.0),
            "bits" => (2f32.powf(g!(p "bits") - 1.0), g!(p "div")),
            "radio" => {
                for i in 0..2 { self.q[i].hp(g!(p "lo"), 0.8); self.q[i + 2].lp(g!(p "hi"), 0.8); }
                (1.0 + g!(p "dirt") / 100.0 * 20.0, 0.0)
            }
            _ => (g!(p "sens") / 100.0, 0.0),
        };
    }
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) {
        let (a, bb) = (self.a, self.b);
        for f in b {
            let x = *f;
            let w = match self.k {
                "saturador" => [soft(x[0] * a) / a.sqrt(), soft(x[1] * a) / a.sqrt()],
                "distorsion" => {
                    let h = self.q[1].st(x);
                    let y = self.q[0].st([soft(h[0] * a), soft(h[1] * a)]);
                    [y[0] * 0.4, y[1] * 0.4]
                }
                "ancho" => {
                    let (m, s) = ((x[0] + x[1]) * 0.5, (x[0] - x[1]) * 0.5 * a);
                    [(m + s) * (1.0 - bb).min(1.0), (m - s) * (1.0 + bb).min(1.0)]
                }
                "anillo" => { let s = self.lfo.next(a) * 1.4; [x[0] * s, x[1] * s] }
                "tremolo" => { let g = 1.0 - bb * (0.5 + 0.5 * self.lfo.next(a)); [x[0] * g, x[1] * g] }
                "autopan" => { let s = self.lfo.next(a) * bb; [x[0] * (1.0 - s).min(1.0), x[1] * (1.0 + s).min(1.0)] }
                "bits" => {
                    self.n += 1.0;
                    if self.n >= bb { self.n -= bb; self.hold = [(x[0] * a).round() / a, (x[1] * a).round() / a]; }
                    self.hold
                }
                "radio" => {
                    let y = self.q[0].st(x);
                    let y = self.q[1].st(y);
                    let y = self.q[2].st([soft(y[0] * a) / a.sqrt(), soft(y[1] * a) / a.sqrt()]);
                    self.q[3].st(y)
                }
                "desplazador" => {
                    // Dos cadenas de filtros todo-paso con 90° entre ellas (Hilbert)
                    const A: [f32; 4] = [0.693_187_9, 0.936_078_74, 0.988_229_5, 0.998_748_8];
                    const B: [f32; 4] = [0.402_192_1, 0.856_170_9, 0.972_291, 0.995_288_5];
                    let m = (x[0] + x[1]) * 0.5;
                    let (mut i, mut q) = (m, m);
                    for k in 0..4 {
                        for (v, c, h) in [(&mut i, A[k], k), (&mut q, B[k], k + 4)] {
                            let h = &mut self.hil[h];
                            let y = c * c * (*v + h[3]) - h[1];
                            *h = [*v, h[0], y, h[2]];
                            *v = y;
                        }
                    }
                    let i1 = std::mem::replace(&mut self.z1, i);
                    self.lfo.0 = (self.lfo.0 + a / FS).rem_euclid(1.0);
                    let (s, c) = (self.lfo.0 * TAU).sin_cos();
                    [i1 * c + q * s; 2]
                }
                _ => {
                    let e = peak(x);
                    self.env += (e - self.env) * if e > self.env { 0.01 } else { 0.0005 };
                    let f = 300.0 * 12f32.powf((self.env * 6.0 * a).min(1.0));
                    self.q[0].bp(f, 2.5);
                    let y = self.q[0].st(x);
                    [y[0] * 2.0, y[1] * 2.0]
                }
            };
            *f = mix(x, w, self.mix);
        }
    }
}

pub fn make(kind: &str, p: &Params) -> Option<Box<dyn Fx>> {
    let voice = |k| Box::new(Voice { s: Spectral::new(), k, mix: 1.0, dry: Line::new(45.0) });
    let modd = |k| Box::new(ModDelay { k, l: Line::new(90.0), lfo: Lfo(0.0), f: 1.0, depth: 0.0, fb: 0.0, mix: 0.5, ms: 10.0, last: [0.0; 2] });
    let filt = |k| Box::new(Filters { k, f: vec![] });
    let band = |side| Box::new(BandDuck { side, det: Bq::default(), eq: Bq::default(), f: 1000.0, thr: 0.0, range: 0.0, env: 0.0, g: 0.0 });
    let mut fx: Box<dyn Fx> = match kind {
        "ruido" => Box::new(Denoise { st: [nnnoiseless::DenoiseState::new(), nnnoiseless::DenoiseState::new()], i: [[0.0; 480]; 2], o: [[0.0; 480]; 2], n: 0, dry: Line::new(22.0), mix: 1.0 }),
        "puerta" => Box::new(Dynamics::new(Dyn::Gate)),
        "expansor" => Box::new(Dynamics::new(Dyn::Exp)),
        "compresor" => Box::new(Dynamics::new(Dyn::Comp)),
        "limitador" => Box::new(Dynamics::new(Dyn::Limit)),
        "ducking" => Box::new(Dynamics::new(Dyn::Duck)),
        "deesser" => band(false),
        "eqducking" => band(true),
        "autonivel" => Box::new(Level { obj: -20.0, max: 12.0, env: 0.0, g: 0.0 }),
        "pasoalto" => filt(0),
        "pasobajo" => filt(1),
        "zumbido" => filt(2),
        "eq" => filt(3),
        "tono" => voice(0),
        "formante" => voice(1),
        "autotune" => voice(2),
        "robot" => voice(3),
        "susurro" => voice(4),
        "armonia" => Box::new(Extra { v: vec![Spectral::new(), Spectral::new()], dry: Line::new(45.0), mix: 0.5, oct: false }),
        "octava" => Box::new(Extra { v: vec![Spectral::new()], dry: Line::new(45.0), mix: 0.5, oct: true }),
        "vocoder" => Box::new(Vocoder { a: vec![], s: vec![], e: [0.0; 20], ph: [0.0; 3], f: [0.0; 3], mix: 1.0, seed: 7 }),
        "coro" => modd(0),
        "flanger" => modd(1),
        "vibrato" => modd(2),
        "duplicador" => modd(3),
        "phaser" => Box::new(Phaser { z: [[0.0; 2]; 6], lfo: Lfo(0.0), f: 0.5, fb: 0.0, mix: 0.5, last: [0.0; 2] }),
        "eco" | "pingpong" => Box::new(Echo { pp: kind == "pingpong", l: Line::new(1510.0), d: 0.0, cur: 0.0, fb: 0.0, mix: 0.0, lp: Bq::default() }),
        "reverb" => Box::new(Reverb::new()),
        k => Box::new(Simple { k: spec(k)?.kind, a: 0.0, b: 0.0, mix: 1.0, lfo: Lfo(0.0), q: Default::default(), env: 0.0, hold: [0.0; 2], n: 0.0, hil: [[0.0; 4]; 8], z1: 0.0 }),
    };
    fx.set(p);
    Some(fx)
}

pub fn defaults(kind: &str) -> Params {
    spec(kind).map(|s| s.params.iter().map(|q| (q.key.to_string(), q.def)).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(f: f32, a: f32, n: usize) -> Vec<Fr> { (0..n).map(|i| [(TAU * f * i as f32 / FS).sin() * a; 2]).collect() }
    /// Voz sintética: pulsos con armónicos
    fn voice(f: f32, n: usize) -> Vec<Fr> {
        (0..n).map(|i| { let t = i as f32 / FS; [(1..20).map(|h| (TAU * f * h as f32 * t).sin() / h as f32).sum::<f32>() * 0.2; 2] }).collect()
    }
    fn go(k: &str, set: &[(&str, f32)], x: &[Fr], sc: Option<&[Fr]>) -> Vec<Fr> {
        let mut p = defaults(k);
        for (a, b) in set { p.insert(a.to_string(), *b); }
        let mut fx = make(k, &p).unwrap();
        let mut y = x.to_vec();
        for (i, c) in y.chunks_mut(BLOCK).enumerate() { let s = sc.map(|s| &s[i * BLOCK..i * BLOCK + c.len()]); fx.run(c, s); }
        y
    }
    fn rms(x: &[Fr]) -> f32 { to_db((x.iter().map(|f| f[0] * f[0]).sum::<f32>() / x.len() as f32).sqrt()) }
    /// Nivel de una frecuencia concreta
    fn at(x: &[Fr], f: f32) -> f32 {
        let (mut a, mut b) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos();
            let t = std::f64::consts::TAU * f as f64 * i as f64 / FS as f64;
            a += v[0] as f64 * w * t.cos(); b += v[0] as f64 * w * t.sin();
        }
        to_db(((a * a + b * b).sqrt() * 4.0 / x.len() as f64) as f32)
    }

    #[test]
    fn hay_13_practicos_y_26_creativos() {
        assert_eq!(SPECS.iter().filter(|s| s.group == "Práctico").count(), 13);
        assert_eq!(SPECS.iter().filter(|s| s.group == "Creativo").count(), 26);
        for s in SPECS { for q in s.params { assert!(q.min < q.max && (q.min..=q.max).contains(&q.def), "{} {}", s.kind, q.key); } }
    }

    #[test]
    fn ningun_efecto_revienta_en_los_extremos() {
        let mut x = voice(140.0, SR);
        x.extend(vec![[0.0; 2]; SR / 2]);
        x.extend(vec![[1.5, -1.5]; SR / 4]);
        x.extend((0..SR / 2).map(|i| if i % 97 < 40 { [1.0, -1.0] } else { [-1.0, 1.0] }));
        for s in SPECS {
            for pick in 0..4 {
                let set: Vec<_> = s.params.iter().enumerate().map(|(i, q)| (q.key, match pick { 0 => q.min, 1 => q.max, 2 => q.def, _ => if i % 2 == 0 { q.min } else { q.max } })).collect();
                let y = go(s.kind, &set, &x, Some(&x));
                let m = y.iter().map(|f| peak(*f)).fold(0.0, f32::max);
                assert!(y.iter().all(|f| f[0].is_finite() && f[1].is_finite()), "{} da valores no válidos", s.kind);
                assert!(m < 60.0, "{} se dispara a {m}", s.kind);
            }
        }
    }

    #[test]
    fn todos_los_efectos_hacen_algo() {
        let x: Vec<Fr> = voice(130.0, SR).iter().enumerate().map(|(i, f)| { let g = if i < SR / 2 { 1.0 } else { 0.004 }; [f[0] * g, f[1] * g * 0.7] }).collect();
        for s in SPECS {
            let set: Vec<(&str, f32)> = match s.kind { "eq" => vec![("g3", 9.0)], "ancho" => vec![("w", 0.0)], _ => vec![] };
            let y = go(s.kind, &set, &x, Some(&x));
            let d: f32 = x.iter().zip(&y).map(|(a, b)| (a[0] - b[0]).powi(2)).sum::<f32>() / x.len() as f32;
            assert!(d.sqrt() > 1e-4, "{} no cambia nada", s.kind);
        }
    }

    #[test]
    fn el_tono_cambia_lo_que_dice() {
        for st in [-12.0, -5.0, 4.0, 7.0, 12.0] {
            let y = go("tono", &[("st", st)], &voice(150.0, SR * 2), None);
            let f = crate::spectral::detect(&y[SR..SR + 2048].iter().map(|f| f[0]).collect::<Vec<_>>());
            let want = 150.0 * 2f32.powf(st / 12.0);
            if (75.0..550.0).contains(&want) {
                let f = f.expect("debe quedar un tono claro");
                assert!((12.0 * (f / want).log2()).abs() < 0.2, "{st} st: {f} Hz, esperado {want}");
            }
        }
    }

    #[test]
    fn autotune_afina_a_la_escala() {
        // 233 Hz queda entre La# y Si; en Do mayor debe ir a La (220) o Si (246,9)
        let y = go("autotune", &[], &voice(226.0, SR * 2), None);
        let f = crate::spectral::detect(&y[SR..SR + 2048].iter().map(|f| f[0]).collect::<Vec<_>>()).unwrap();
        assert!((12.0 * (f / 220.0).log2()).abs() < 0.2, "{f}");
    }

    #[test]
    fn dinamica_correcta() {
        let loud = tone(1000.0, db(-6.0), SR);
        let quiet = tone(1000.0, db(-60.0), SR);
        assert!(rms(&go("puerta", &[], &quiet, None)[SR / 2..]) < -90.0);
        assert!((rms(&go("puerta", &[], &loud, None)[SR / 2..]) - rms(&loud)).abs() < 0.3);
        // -6 dB con umbral -20 y 3:1 debe bajar 9,3 dB
        let c = rms(&go("compresor", &[("make", 0.0)], &loud, None)[SR / 2..]) - rms(&loud);
        assert!((c + 9.3).abs() < 1.0, "comprime {c}");
        let y = go("limitador", &[("ceil", -10.0)], &tone(200.0, 2.0, SR), None);
        assert!(y.iter().map(|f| peak(*f)).fold(0.0, f32::max) <= db(-10.0) + 1e-4);
        let d = rms(&go("ducking", &[], &loud, Some(&loud))[SR / 2..]) - rms(&loud);
        assert!((d + 14.0).abs() < 0.5, "ducking {d}");
        let d = rms(&go("ducking", &[], &loud, Some(&quiet))[SR / 2..]) - rms(&loud);
        assert!(d.abs() < 0.1);
    }

    #[test]
    fn filtros_correctos() {
        for (k, set, f, want) in [
            ("pasoalto", vec![("f", 200.0)], 50.0, -48.0), ("pasoalto", vec![("f", 200.0)], 2000.0, 0.0),
            ("pasobajo", vec![("f", 2000.0)], 8000.0, -50.0), ("zumbido", vec![], 50.0, -44.0), ("zumbido", vec![], 1000.0, 0.0),
            ("eq", vec![("g3", 6.0)], 1000.0, 6.0), ("eq", vec![("g1", -9.0)], 30.0, -9.0), ("eq", vec![("g5", 9.0)], 18000.0, 9.0), ("eq", vec![("g5", 9.0)], 200.0, 0.0),
        ] {
            let x = tone(f, 0.1, SR * 2);
            let d = at(&go(k, &set, &x, None)[SR..], f) - at(&x[SR..], f);
            if want < -40.0 { assert!(d < want + 6.0, "{k} {f}: {d}"); } else { assert!((d - want).abs() < 0.8, "{k} {f}: {d}, esperado {want}"); }
        }
    }

    #[test]
    fn el_desplazador_mueve_la_frecuencia() {
        let y = go("desplazador", &[("f", 100.0), ("mix", 100.0)], &tone(1000.0, 0.3, SR * 2), None);
        let (up, down) = (at(&y[SR..], 1100.0), at(&y[SR..], 900.0));
        assert!((up - down).abs() > 30.0, "{up} {down}");
        assert!(up > down, "debe subir");
    }

    #[test]
    fn el_reductor_quita_ruido() {
        let mut s = 1u32;
        let n: Vec<Fr> = (0..SR * 4).map(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); [(s as f32 / u32::MAX as f32 - 0.5) * 0.05; 2] }).collect();
        let d = rms(&go("ruido", &[], &n, None)[SR * 3..]) - rms(&n);
        assert!(d < -10.0, "solo baja {d} dB");
    }

    #[test]
    fn la_latencia_declarada_es_la_real() {
        // Correlación entre entrada y salida con cada efecto en posición neutra
        for (k, set) in [("tono", vec![("st", 0.0)]), ("ruido", vec![("mix", 0.0)]), ("limitador", vec![("ceil", 0.0)]), ("robot", vec![("mix", 0.0)]), ("octava", vec![("mix", 0.0)])] {
            let mut x = voice(140.0, SR);
            for (i, f) in x.iter_mut().enumerate() { let g = if (SR / 2..SR / 2 + 4000).contains(&i) { 1.0 } else { 0.0 }; *f = [f[0] * g; 2]; }
            let y = go(k, &set, &x, None);
            let lat = make(k, &defaults(k)).unwrap().latency();
            let best = (0..3000).max_by(|a, b| { let c = |d: usize| (SR / 2..SR / 2 + 4000).map(|i| x[i][0] * y[i + d][0]).sum::<f32>(); c(*a).total_cmp(&c(*b)) }).unwrap();
            assert!(best.abs_diff(lat) <= 2, "{k}: declara {lat}, mide {best}");
        }
    }
}
