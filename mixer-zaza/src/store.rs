//! Guardado seguro: nunca deja un fichero a medias y conserva la copia anterior.
use crate::model::Config;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub fn base() -> PathBuf {
    if let Some(d) = std::env::var_os("MIXER_ZAZA_DIR") { return d.into(); }
    let root = std::env::var_os("APPDATA").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(root).join("MixerZaza")
}

pub fn write(p: &Path, c: &Config) -> std::io::Result<()> {
    fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(serde_json::to_string_pretty(c)?.as_bytes())?;
    f.sync_all()?;
    drop(f);
    if read(p).is_some() { let _ = fs::copy(p, p.with_extension("bak")); }
    fs::rename(&tmp, p)
}
fn read(p: &Path) -> Option<Config> {
    let mut c: Config = serde_json::from_str(&fs::read_to_string(p).ok()?).ok()?;
    c.sanitize();
    Some(c)
}
pub fn load(p: &Path) -> Config {
    read(p).or_else(|| read(&p.with_extension("bak"))).unwrap_or_default()
}

pub fn log(msg: &str) {
    use std::sync::Mutex;
    static L: Mutex<()> = Mutex::new(());
    let _g = L.lock();
    let p = base().join("registro.txt");
    let _ = fs::create_dir_all(base());
    if fs::metadata(&p).is_ok_and(|m| m.len() > 1_000_000) { let _ = fs::rename(&p, base().join("registro-anterior.txt")); }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&p) {
        let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let _ = writeln!(f, "{} {msg}", stamp(s as i64));
    }
}
/// Fecha y hora UTC legibles sin depender de otra biblioteca.
pub fn stamp(s: i64) -> String {
    let (d, t) = (s.div_euclid(86400), s.rem_euclid(86400));
    let z = d + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{day:02} {:02}-{:02}-{:02}", yoe + era * 400 + (m <= 2) as i64, t / 3600, t / 60 % 60, t % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sobrevive_a_un_fichero_danado() {
        let d = std::env::temp_dir().join(format!("zaza-{}", std::process::id()));
        let p = d.join("c.json");
        let mut c = Config::default();
        c.strips[0].name = "Uno".into();
        write(&p, &c).unwrap();
        c.strips[0].name = "Dos".into();
        write(&p, &c).unwrap();
        assert_eq!(load(&p).strips[0].name, "Dos");
        fs::write(&p, "{\"strips\": [{\"na").unwrap();
        assert_eq!(load(&p).strips[0].name, "Uno");
        fs::write(&p, r#"{"strips":[{"id":1,"gain":1e30,"outs":[true],"chain":[{"kind":"noexiste"},{"kind":"eq","p":{"g1":999}}]},{"id":1}],"skin":"x"}"#).unwrap();
        let c = load(&p);
        assert_eq!((c.strips[0].gain, c.strips[0].chain.len(), c.strips[0].chain[0].p["g1"]), (12.0, 1, 15.0));
        assert_ne!(c.strips[0].id, c.strips[1].id);
        assert_eq!(c.buses.len(), 6);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn fecha() { assert_eq!(stamp(1_798_675_200), "2026-12-31 00-00-00"); }
}
