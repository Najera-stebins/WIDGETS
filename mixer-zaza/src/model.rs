//! Configuración completa del mezclador. Se guarda tal cual en disco.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const N_BUS: usize = 6;
pub const N_OUT: usize = 6;
pub const MAX_STRIPS: usize = 16;
pub const MAX_NODES: usize = 16;

pub type Params = BTreeMap<String, f32>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Source {
    Nada,
    /// Dispositivo de grabación; `device` vacío = el predeterminado de Windows.
    Mic { device: String },
    /// Un programa concreto, por nombre de ejecutable.
    App { exe: String },
    /// Todo lo que suena, salvo este mezclador o, si se indica, salvo `except`.
    Pc { except: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: u32,
    pub kind: String,
    pub on: bool,
    pub p: Params,
}
impl Default for Node {
    fn default() -> Self {
        Node { id: 0, kind: "eq".into(), on: true, p: Params::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Strip {
    pub id: u32,
    pub name: String,
    pub src: Source,
    pub gain: f32,
    pub mute: bool,
    pub solo: bool,
    pub outs: Vec<bool>,
    pub buses: Vec<bool>,
    pub delay: f32,
    pub fx_on: bool,
    pub chain: Vec<Node>,
    pub voice: String,
    pub voice_on: bool,
}
impl Default for Strip {
    fn default() -> Self {
        Strip {
            id: 0, name: "Canal".into(), src: Source::Nada, gain: 0.0, mute: false, solo: false,
            outs: vec![false; N_OUT], buses: vec![false; N_BUS], delay: 0.0, fx_on: true,
            chain: vec![], voice: String::new(), voice_on: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Port {
    pub name: String,
    /// "-" = ninguno, "" = el predeterminado de Windows, u otro id.
    pub device: String,
    pub gain: f32,
    pub mute: bool,
    pub rec: bool,
}
impl Default for Port {
    fn default() -> Self {
        Port { name: String::new(), device: "-".into(), gain: 0.0, mute: false, rec: false }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkey {
    pub keys: String,
    pub action: String,
}
impl Default for Hotkey {
    fn default() -> Self {
        Hotkey { keys: String::new(), action: String::new() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub strips: Vec<Strip>,
    pub outs: Vec<Port>,
    pub buses: Vec<Port>,
    pub latency: String,
    pub align: bool,
    pub skin: String,
    pub hotkeys: Vec<Hotkey>,
    pub rec_dir: String,
    pub remote: bool,
}

impl Default for Config {
    fn default() -> Self {
        let strip = |id, name: &str, src, buses: &[usize]| Strip {
            id, name: name.into(), src,
            buses: (0..N_BUS).map(|i| buses.contains(&i)).collect(),
            ..Default::default()
        };
        let mut c = Config {
            strips: vec![
                strip(1, "Micrófono", Source::Mic { device: String::new() }, &[0]),
                strip(2, "Juego", Source::Nada, &[1]),
                strip(3, "Música", Source::Nada, &[]),
                strip(4, "Chat", Source::Nada, &[]),
            ],
            outs: (0..N_OUT).map(|i| Port {
                name: ["Cascos", "Altavoces", "Salida 3", "Salida 4", "Salida 5", "Salida 6"][i].into(),
                device: if i == 0 { "".into() } else { "-".into() },
                ..Default::default()
            }).collect(),
            buses: (0..N_BUS).map(|i| Port {
                name: ["Voz", "Juego", "Bus 3", "Bus 4", "Bus 5", "Bus 6"][i].into(),
                rec: i < 2,
                ..Default::default()
            }).collect(),
            latency: "equilibrada".into(),
            align: true,
            skin: "noche".into(),
            hotkeys: vec![
                Hotkey { keys: "Ctrl+Alt+F9".into(), action: "mute:1".into() },
                Hotkey { keys: "Ctrl+Alt+R".into(), action: "rec".into() },
                Hotkey { keys: "Ctrl+Alt+V".into(), action: "voice:1".into() },
            ],
            rec_dir: String::new(),
            remote: false,
        };
        c.sanitize();
        c
    }
}

fn lim(x: &mut f32, lo: f32, hi: f32) {
    *x = if x.is_finite() { x.clamp(lo, hi) } else { 0f32.clamp(lo, hi) };
}
fn cut(s: &mut String, n: usize) {
    if s.chars().count() > n {
        *s = s.chars().take(n).collect();
    }
}

impl Config {
    /// Deja cualquier configuración, aunque venga de un fichero dañado, en valores utilizables.
    pub fn sanitize(&mut self) {
        self.strips.truncate(MAX_STRIPS);
        let mut used = std::collections::HashSet::new();
        for s in &mut self.strips {
            if s.id == 0 || !used.insert(s.id) {
                s.id = (1..).find(|i| !used.contains(i)).unwrap();
                used.insert(s.id);
            }
            cut(&mut s.name, 24);
            lim(&mut s.gain, -60.0, 12.0);
            lim(&mut s.delay, 0.0, 500.0);
            s.outs.resize(N_OUT, false);
            s.buses.resize(N_BUS, false);
            // Un programa ya suena por Windows: enviarlo otra vez a los cascos lo duplicaría.
            if !matches!(s.src, Source::Mic { .. }) {
                s.outs.fill(false);
            }
            s.chain.retain(|n| crate::fx::spec(&n.kind).is_some());
            s.chain.truncate(MAX_NODES);
            let mut ids = std::collections::HashSet::new();
            for n in &mut s.chain {
                if n.id == 0 || !ids.insert(n.id) {
                    n.id = (1..).find(|i| !ids.contains(i)).unwrap();
                    ids.insert(n.id);
                }
                let sp = crate::fx::spec(&n.kind).unwrap();
                n.p.retain(|k, _| sp.params.iter().any(|q| q.key == k));
                for q in sp.params {
                    let v = n.p.entry(q.key.into()).or_insert(q.def);
                    *v = if v.is_finite() { v.clamp(q.min, q.max) } else { q.def };
                }
            }
            if !s.voice.is_empty() && crate::voices::find(&s.voice).is_none() {
                s.voice.clear();
            }
            if s.voice.is_empty() {
                s.voice_on = false;
            }
        }
        for (v, n) in [(&mut self.outs, N_OUT), (&mut self.buses, N_BUS)] {
            v.resize(n, Port::default());
            for p in v {
                cut(&mut p.name, 24);
                lim(&mut p.gain, -60.0, 12.0);
            }
        }
        if !["baja", "equilibrada", "estable"].contains(&self.latency.as_str()) {
            self.latency = "equilibrada".into();
        }
        if !["noche", "grafito", "violeta", "oceano", "ambar", "claro"].contains(&self.skin.as_str()) {
            self.skin = "noche".into();
        }
        self.hotkeys.truncate(40);
    }
    /// Margen de cola por dispositivo, en muestras.
    pub fn target(&self) -> usize {
        match self.latency.as_str() {
            "baja" => 720,
            "estable" => 2880,
            _ => 1200,
        }
    }
}
