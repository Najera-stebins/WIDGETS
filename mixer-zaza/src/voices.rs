//! Biblioteca de voces: cada una es un tono, unos formantes y una cadena de efectos.
use crate::fx::{self, Fx};
use crate::spectral::{self, Mode, Spectral};
use crate::Fr;
use serde::Serialize;
use std::sync::OnceLock;

#[derive(Serialize)]
pub struct Voice {
    pub name: &'static str,
    pub cat: &'static str,
    /// Retardo añadido, en ms
    pub ms: f32,
    #[serde(skip)]
    pub pitch: f32,
    #[serde(skip)]
    pub formant: f32,
    #[serde(skip)]
    pub mode: Mode,
    #[serde(skip)]
    pub chain: Vec<(&'static str, crate::model::Params)>,
}

fn parse(l: &'static str) -> Option<Voice> {
    let c: Vec<&str> = l.split('|').collect();
    let mut chain = vec![];
    for part in c.get(5)?.split(';').filter(|s| !s.is_empty()) {
        let (kind, ps) = part.split_once(':')?;
        let sp = fx::spec(kind)?;
        let mut p = fx::defaults(kind);
        for kv in ps.split(',').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=')?;
            let q = sp.params.iter().find(|q| q.key == k)?;
            p.insert(k.into(), v.parse::<f32>().ok()?.clamp(q.min, q.max));
        }
        chain.push((sp.kind, p));
    }
    let mut v = Voice {
        name: c[0], cat: c[1], ms: 0.0, pitch: c[2].parse().ok()?, formant: c[3].parse().ok()?,
        mode: match c[4] { "r" => Mode::Robot, "s" => Mode::Whisper, "n" => Mode::Normal, _ => return None },
        chain,
    };
    v.ms = v.build().iter().map(|f| f.latency()).sum::<usize>() as f32 / 48.0;
    Some(v)
}

pub fn all() -> &'static [Voice] {
    static V: OnceLock<Vec<Voice>> = OnceLock::new();
    V.get_or_init(|| include_str!("voces.txt").lines().filter(|l| !l.starts_with('#')).filter_map(parse).collect())
}
pub fn find(name: &str) -> Option<&'static Voice> {
    all().iter().find(|v| v.name == name)
}

struct Core(Spectral);
impl Fx for Core {
    fn set(&mut self, _: &crate::model::Params) {}
    fn run(&mut self, b: &mut [Fr], _: Option<&[Fr]>) { self.0.process(b) }
    fn latency(&self) -> usize { spectral::LATENCY }
}

impl Voice {
    pub fn build(&self) -> Vec<Box<dyn Fx>> {
        let mut v: Vec<Box<dyn Fx>> = vec![];
        if self.pitch != 0.0 || self.formant != 0.0 || self.mode != Mode::Normal {
            let mut s = Spectral::new();
            (s.pitch, s.formant, s.mode) = (self.pitch, self.formant, self.mode);
            v.push(Box::new(Core(s)));
        }
        v.extend(self.chain.iter().filter_map(|(k, p)| fx::make(k, p)));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn todas_las_voces_se_cargan_y_suenan() {
        let lines = include_str!("voces.txt").lines().filter(|l| !l.starts_with('#')).count();
        assert_eq!(all().len(), lines, "alguna línea está mal escrita");
        assert!(lines >= 103);
        let mut names = std::collections::HashSet::new();
        for v in all() {
            assert!(names.insert(v.name), "repetida {}", v.name);
            let mut ch = v.build();
            let (mut e, mut pk) = (0.0f32, 0.0f32);
            for b in 0..200 {
                let mut x: Vec<Fr> = (0..240).map(|i| {
                    let t = (b * 240 + i) as f32 / 48_000.0;
                    [(1..18).map(|h| (std::f32::consts::TAU * 140.0 * h as f32 * t).sin() / h as f32).sum::<f32>() * 0.15; 2]
                }).collect();
                for f in &mut ch { f.run(&mut x, None); }
                for f in x { assert!(f[0].is_finite()); e += f[0] * f[0]; pk = pk.max(f[0].abs()); }
            }
            let r = crate::to_db((e / 48_000.0).sqrt());
            assert!(r > -45.0 && pk < 4.0, "{}: nivel {r} dB, pico {pk}", v.name);
        }
    }
}
