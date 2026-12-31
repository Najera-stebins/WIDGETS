//! El grafo de mezcla. Se ejecuta en un único hilo y no espera nunca a nadie.
use crate::drift::{DriftReader, Ring};
use crate::fx::{self, Fx};
use crate::model::*;
use crate::{db, Fr, BLOCK};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::Arc;

pub enum Cmd {
    Config(Box<Config>),
    /// Conecta la entrada de un canal. El último dato: puede callar sin que sea un fallo.
    Source(u32, Option<Arc<Ring>>, bool),
    OutSink(usize, Option<Arc<Ring>>),
    BusSink(usize, Option<Arc<Ring>>),
    /// Conecta o desconecta todas las pistas de grabación en el mismo instante.
    Taps(Vec<Option<Arc<Ring>>>),
}

/// Medidores que lee la interfaz sin parar el audio.
pub struct Meters {
    pub strip: Vec<[AtomicU32; 6]>, // id, pico, reducción, ppm, cola ms, cortes
    pub bus: Vec<AtomicU32>,
    pub out: Vec<AtomicU32>,
    pub load: AtomicU32,
    pub late: AtomicU32,
    pub blocks: AtomicU32,
}
impl Meters {
    pub fn new() -> Arc<Self> {
        let v = |n| (0..n).map(|_| AtomicU32::new(0)).collect::<Vec<_>>();
        Arc::new(Meters {
            strip: (0..MAX_STRIPS).map(|_| Default::default()).collect(),
            bus: v(N_BUS), out: v(N_OUT),
            load: AtomicU32::new(0), late: AtomicU32::new(0), blocks: AtomicU32::new(0),
        })
    }
}
pub fn take(a: &AtomicU32) -> f32 {
    f32::from_bits(a.swap(0, Relaxed))
}
fn peak_to(a: &AtomicU32, v: f32) {
    if v > f32::from_bits(a.load(Relaxed)) {
        a.store(v.to_bits(), Relaxed);
    }
}

struct Slot { id: u32, kind: String, on: bool, src: u32, fx: Box<dyn Fx>, p: Params }

struct Chan {
    c: Strip,
    reader: Option<DriftReader>,
    chain: Vec<Slot>,
    voice: Vec<Box<dyn Fx>>,
    voice_name: String,
    g: f32,
    delay: Vec<Fr>,
    dpos: usize,
    dlen: usize,
    buf: [Fr; BLOCK],
    pre: [Fr; BLOCK],
    bus_buf: [Fr; BLOCK],
    og: [f32; N_OUT],
    bg: [f32; N_BUS],
}

const DELAY_CAP: usize = 48_000;

impl Chan {
    fn new(c: Strip) -> Self {
        Chan {
            c, reader: None, chain: vec![], voice: vec![], voice_name: String::new(), g: 0.0,
            delay: vec![[0.0; 2]; DELAY_CAP], dpos: 0, dlen: 0,
            buf: [[0.0; 2]; BLOCK], pre: [[0.0; 2]; BLOCK], bus_buf: [[0.0; 2]; BLOCK],
            og: [0.0; N_OUT], bg: [0.0; N_BUS],
        }
    }
    fn latency(&self) -> usize {
        let a: usize = if self.c.fx_on { self.chain.iter().filter(|s| s.on).map(|s| s.fx.latency()).sum() } else { 0 };
        a + self.voice.iter().map(|f| f.latency()).sum::<usize>()
    }
    fn apply(&mut self, c: Strip) {
        // Se conserva cada efecto por su id: mover un mando no corta su cola ni hace clic.
        let mut old: Vec<Slot> = std::mem::take(&mut self.chain);
        for n in &c.chain {
            let src = n.p.get("src").map_or(0, |v| v.round() as u32);
            let mut s = match old.iter().position(|s| s.id == n.id && s.kind == n.kind) {
                Some(i) => old.swap_remove(i),
                None => match fx::make(&n.kind, &n.p) {
                    Some(fx) => Slot { id: n.id, kind: n.kind.clone(), on: n.on, src, fx, p: n.p.clone() },
                    None => continue,
                },
            };
            if s.p != n.p {
                s.fx.set(&n.p);
                s.p = n.p.clone();
            }
            (s.on, s.src) = (n.on, src);
            self.chain.push(s);
        }
        let want = if c.voice_on { c.voice.as_str() } else { "" };
        if want != self.voice_name {
            self.voice_name = want.to_string();
            self.voice = crate::voices::find(want).map(|v| v.build()).unwrap_or_default();
        }
        self.c = c;
    }
}

pub struct Mixer {
    cfg: Config,
    ch: Vec<Chan>,
    outs: Vec<Option<Arc<Ring>>>,
    buses: Vec<Option<Arc<Ring>>>,
    taps: Vec<Option<Arc<Ring>>>,
    og: [f32; N_OUT],
    bg: [f32; N_BUS],
    pub m: Arc<Meters>,
}

/// Límite de seguridad final: intacto hasta -1 dB y luego se redondea sin pasar de 0.
fn safe(x: f32) -> f32 {
    let a = x.abs();
    if !x.is_finite() { 0.0 } else if a <= 0.89 { x } else { x.signum() * (0.89 + 0.11 * ((a - 0.89) / 0.11).tanh()) }
}

impl Mixer {
    pub fn new(cfg: Config, m: Arc<Meters>) -> Self {
        let mut x = Mixer {
            cfg: Config::default(), ch: vec![], outs: vec![None; N_OUT], buses: vec![None; N_BUS],
            taps: vec![None; N_BUS + 1], og: [0.0; N_OUT], bg: [0.0; N_BUS], m,
        };
        x.command(Cmd::Config(Box::new(cfg)));
        x
    }

    pub fn command(&mut self, c: Cmd) {
        match c {
            Cmd::Config(c) => {
                let mut old = std::mem::take(&mut self.ch);
                for s in &c.strips {
                    let mut ch = match old.iter().position(|o| o.c.id == s.id) {
                        Some(i) => old.swap_remove(i),
                        None => Chan::new(s.clone()),
                    };
                    ch.apply(s.clone());
                    if let Some(r) = &mut ch.reader { r.set_base(c.target()); }
                    self.ch.push(ch);
                }
                self.cfg = *c;
            }
            Cmd::Source(id, ring, gappy) => {
                let t = self.cfg.target();
                if let Some(c) = self.ch.iter_mut().find(|c| c.c.id == id) {
                    c.reader = ring.map(|r| DriftReader::new(r, t, gappy));
                }
            }
            Cmd::OutSink(i, r) => self.outs[i] = r,
            Cmd::BusSink(i, r) => self.buses[i] = r,
            Cmd::Taps(t) => self.taps = t,
        }
    }

    /// Rehace canales y efectos conservando los dispositivos conectados.
    pub fn reset(&mut self, cfg: Config) {
        let mut readers: Vec<_> = self.ch.iter_mut().filter_map(|c| c.reader.take().map(|r| (c.c.id, r))).collect();
        self.ch.clear();
        self.command(Cmd::Config(Box::new(cfg)));
        for c in &mut self.ch {
            if let Some(i) = readers.iter().position(|r| r.0 == c.c.id) { c.reader = Some(readers.swap_remove(i).1); }
        }
    }

    pub fn block(&mut self) {
        let solo = self.ch.iter().any(|c| c.c.solo);
        for c in &mut self.ch {
            match &mut c.reader {
                Some(r) => r.read(&mut c.buf),
                None => c.buf.fill([0.0; 2]),
            }
            let goal = if c.c.mute || (solo && !c.c.solo) { 0.0 } else { db(c.c.gain) };
            ramp(&mut c.buf, &mut c.g, goal);
            c.pre = c.buf;
        }
        let align = self.cfg.align;
        let maxlat = if align { self.ch.iter().map(|c| c.latency()).max().unwrap_or(0) } else { 0 };

        for i in 0..self.ch.len() {
            // La señal de control se toma antes de los efectos: el orden de canales no importa.
            let sc: Vec<Option<[Fr; BLOCK]>> = self.ch[i].chain.iter()
                .map(|s| if s.src > 0 { self.ch.get(s.src as usize - 1).filter(|k| k.c.id != self.ch[i].c.id).map(|k| k.pre) } else { None })
                .collect();
            let c = &mut self.ch[i];
            let mut gr = 0.0f32;
            if c.c.fx_on {
                for (s, sc) in c.chain.iter_mut().zip(&sc) {
                    if s.on {
                        s.fx.run(&mut c.buf, sc.as_ref().map(|b| &b[..]));
                        gr = gr.max(s.fx.gr());
                    }
                }
            }
            for f in &mut c.voice { f.run(&mut c.buf, None); }
            let mut pk = 0.0f32;
            let mut bad = false;
            for f in &c.buf {
                bad |= !(f[0].is_finite() && f[1].is_finite());
                pk = pk.max(f[0].abs()).max(f[1].abs());
            }
            if bad {
                // Un valor imposible dejaría el efecto mudo para siempre: se reconstruye.
                c.buf.fill([0.0; 2]);
                for s in &mut c.chain { if let Some(f) = fx::make(&s.kind, &s.p) { s.fx = f; } }
                c.voice = crate::voices::find(&c.voice_name).map(|v| v.build()).unwrap_or_default();
                pk = 0.0;
            }
            // Lo que va a grabación se retrasa lo justo para que todos los canales coincidan.
            let want = ((c.c.delay * 48.0) as usize + maxlat.saturating_sub(c.latency()) * align as usize).min(DELAY_CAP - BLOCK * 2);
            let from = std::mem::replace(&mut c.dlen, want);
            for k in 0..BLOCK {
                c.delay[c.dpos] = c.buf[k];
                let rd = |d: usize| c.delay[(c.dpos + DELAY_CAP - d) % DELAY_CAP];
                c.bus_buf[k] = if from == want { rd(want) } else {
                    let (a, b, t) = (rd(from), rd(want), k as f32 / BLOCK as f32);
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                };
                c.dpos = (c.dpos + 1) % DELAY_CAP;
            }
            if let Some(m) = self.m.strip.get(i) {
                m[0].store(c.c.id, Relaxed);
                peak_to(&m[1], pk);
                peak_to(&m[2], gr);
                let (ppm, fill, cuts) = c.reader.as_ref().map_or((0.0, 0.0, 0), |r| (r.ppm(), r.fill_ms(), r.underruns + r.jumps));
                m[3].store(ppm.to_bits(), Relaxed);
                m[4].store(fill.to_bits(), Relaxed);
                m[5].store(cuts, Relaxed);
            }
        }
        for m in self.m.strip.iter().skip(self.ch.len()) { m[0].store(0, Relaxed); }

        let mut total = [[0.0f32; 2]; BLOCK];
        for b in 0..N_BUS {
            let mut x = [[0.0f32; 2]; BLOCK];
            for c in &mut self.ch {
                let goal = c.c.buses[b] as u8 as f32;
                add(&mut x, &c.bus_buf, &mut c.bg[b], goal);
            }
            finish(&mut x, &self.cfg.buses[b], &mut self.bg[b], &self.m.bus[b]);
            if self.cfg.buses[b].rec { for (t, f) in total.iter_mut().zip(&x) { t[0] += f[0]; t[1] += f[1]; } }
            if let Some(r) = &self.buses[b] { r.push(&x); }
            if let Some(r) = &self.taps[b] { r.push(&x); }
        }
        if let Some(Some(r)) = self.taps.get(N_BUS) {
            for f in &mut total { *f = [safe(f[0]), safe(f[1])]; }
            r.push(&total);
        }
        for o in 0..N_OUT {
            let mut x = [[0.0f32; 2]; BLOCK];
            for c in &mut self.ch {
                let goal = c.c.outs[o] as u8 as f32;
                add(&mut x, &c.buf, &mut c.og[o], goal);
            }
            finish(&mut x, &self.cfg.outs[o], &mut self.og[o], &self.m.out[o]);
            if let Some(r) = &self.outs[o] { r.push(&x); }
        }
        self.m.blocks.fetch_add(1, Relaxed);
    }
}

fn ramp(b: &mut [Fr], g: &mut f32, goal: f32) {
    let step = (goal - *g) / b.len() as f32;
    for f in b.iter_mut() { *g += step; *f = [f[0] * *g, f[1] * *g]; }
    *g = goal;
}
fn add(x: &mut [Fr], s: &[Fr], g: &mut f32, goal: f32) {
    if *g == 0.0 && goal == 0.0 { return; }
    let step = (goal - *g) / x.len() as f32;
    for (x, s) in x.iter_mut().zip(s) { *g += step; x[0] += s[0] * *g; x[1] += s[1] * *g; }
    *g = goal;
}
fn finish(x: &mut [Fr], p: &Port, g: &mut f32, m: &AtomicU32) {
    ramp(x, g, if p.mute { 0.0 } else { db(p.gain) });
    let mut pk = 0.0f32;
    for f in x { pk = pk.max(f[0].abs()).max(f[1].abs()); *f = [safe(f[0]), safe(f[1])]; }
    peak_to(m, pk);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        let mut c = Config::default();
        for s in &mut c.strips { s.src = Source::Mic { device: String::new() }; s.outs[0] = true; }
        c.sanitize();
        c
    }
    struct Rig { m: Mixer, ins: Vec<Arc<Ring>>, bus: Vec<Arc<Ring>>, out: Arc<Ring> }
    fn rig(c: Config) -> Rig {
        let mut m = Mixer::new(c.clone(), Meters::new());
        let ins: Vec<_> = c.strips.iter().map(|s| { let r = Ring::new(9600); m.command(Cmd::Source(s.id, Some(r.clone()), false)); r }).collect();
        let bus: Vec<_> = (0..N_BUS).map(|i| { let r = Ring::new(48_000); m.command(Cmd::BusSink(i, Some(r.clone()))); r }).collect();
        let out = Ring::new(48_000);
        m.command(Cmd::OutSink(0, Some(out.clone())));
        Rig { m, ins, bus, out }
    }
    fn run(r: &mut Rig, lv: &[f32], n: usize) -> (Vec<f32>, f32) {
        for _ in 0..n {
            for (i, x) in r.ins.iter().enumerate() { x.push(&[[lv[i]; 2]; BLOCK]); }
            r.m.block();
        }
        let last = |r: &Ring| { let mut l = 0.0; while let Some(f) = r.pop() { l = f[0]; } l };
        (r.bus.iter().map(|b| last(b)).collect(), last(&r.out))
    }

    #[test]
    fn la_musica_se_oye_pero_no_llega_a_la_grabacion() {
        let mut r = rig(cfg()); // el canal 3, música, sin ningún bus
        let (b, o) = run(&mut r, &[0.1, 0.2, 0.3, 0.0], 60);
        assert!((b[0] - 0.1).abs() < 1e-3, "voz {b:?}");
        assert!((b[1] - 0.2).abs() < 1e-3, "juego {b:?}");
        assert!(b[2..].iter().all(|v| *v == 0.0), "la música se ha colado: {b:?}");
        assert!((o - 0.6).abs() < 2e-3, "los cascos oyen todo: {o}");
    }

    #[test]
    fn silenciar_y_solo() {
        let mut c = cfg();
        c.strips[0].mute = true;
        let mut r = rig(c.clone());
        assert!((run(&mut r, &[0.1, 0.2, 0.3, 0.0], 60).1 - 0.5).abs() < 2e-3);
        c.strips[0].mute = false;
        c.strips[2].solo = true;
        r.m.command(Cmd::Config(Box::new(c)));
        let (b, o) = run(&mut r, &[0.1, 0.2, 0.3, 0.0], 60);
        assert!((o - 0.3).abs() < 2e-3 && b[0] == 0.0);
    }

    #[test]
    fn nunca_supera_el_maximo_ni_deja_pasar_valores_rotos() {
        let mut r = rig(cfg());
        let (_, o) = run(&mut r, &[2.0, 2.0, 2.0, 2.0], 60);
        assert!(o <= 1.0 && o > 0.95);
        let (_, o) = run(&mut r, &[f32::NAN, 0.2, 0.0, 0.0], 20);
        assert!(o.is_finite());
        let (_, o) = run(&mut r, &[0.1, 0.2, 0.0, 0.0], 60);
        assert!((o - 0.3).abs() < 2e-3, "debe recuperarse: {o}");
    }

    #[test]
    fn las_pistas_quedan_alineadas_aunque_una_lleve_efectos_lentos() {
        let mut c = cfg();
        c.strips[0].voice = "Grave".into();
        c.strips[0].voice_on = true;
        c.strips[0].chain = vec![Node { id: 1, kind: "ruido".into(), on: true, p: fx::defaults("ruido") }];
        c.sanitize();
        let r = rig(c);
        let lat = r.m.ch[0].latency();
        assert_eq!(lat, 960 + crate::spectral::LATENCY);
        let mut r = r;
        run(&mut r, &[0.0, 0.0, 0.0, 0.0], 30);
        assert_eq!(r.m.ch[1].dlen, lat, "el juego espera a la voz");
        assert_eq!(r.m.ch[0].dlen, 0);
    }

    #[test]
    fn cambiar_un_mando_no_reinicia_los_efectos() {
        let mut c = cfg();
        c.strips[0].chain = vec![Node { id: 5, kind: "reverb".into(), on: true, p: fx::defaults("reverb") }];
        let mut r = rig(c.clone());
        run(&mut r, &[0.3, 0.0, 0.0, 0.0], 100);
        let a = &*r.m.ch[0].chain[0].fx as *const dyn Fx as *const u8;
        c.strips[0].chain[0].p.insert("mix".into(), 50.0);
        r.m.command(Cmd::Config(Box::new(c)));
        assert_eq!(a, &*r.m.ch[0].chain[0].fx as *const dyn Fx as *const u8);
    }

    #[test]
    fn va_sobrado_de_tiempo_con_carga_alta() {
        let mut c = cfg();
        c.strips = (1..=8).map(|i| Strip {
            id: i, src: Source::Mic { device: String::new() }, buses: vec![true; 6], voice: "Demonio".into(), voice_on: true,
            chain: ["ruido", "eq", "compresor", "reverb", "limitador"].iter().enumerate().map(|(k, f)| Node { id: k as u32 + 1, kind: f.to_string(), on: true, p: fx::defaults(f) }).collect(),
            ..Default::default()
        }).collect();
        c.sanitize();
        let mut r = rig(c);
        let t = std::time::Instant::now();
        run(&mut r, &[0.1; 8], 200); // 1 segundo de audio
        let s = t.elapsed().as_secs_f32();
        eprintln!("8 canales cargados: {:.0} % de un núcleo", s * 100.0);
        assert!(s < 0.7, "{s}");
    }
}
