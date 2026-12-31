//! Windows: dispositivos y programas mediante WASAPI.
use crate::model::{Hotkey, Source};
use crate::{Fr, SR};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use wasapi::{AudioClient, DeviceEnumerator, Direction, SampleType, StreamMode, WaveFormat};
use windows::core::{w, Interface, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, STILL_ACTIVE};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type R<T> = Result<T, String>;
fn txt(e: impl std::fmt::Display) -> String {
    let s = e.to_string();
    // Los fallos más habituales, en cristiano
    for (code, m) in [
        ("88890004", "Dispositivo desconectado"), ("8889000A", "Otro programa lo usa en modo exclusivo"),
        ("80070005", "Windows no permite usar el micrófono: Configuración > Privacidad > Micrófono"),
        ("80070490", "No hay ningún dispositivo conectado"), ("88890010", "El servicio de audio de Windows está parado"),
    ] { if s.to_uppercase().contains(code) { return m.into(); } }
    s
}
fn com() {
    thread_local!(static ON: () = unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); });
    ON.with(|_| ());
}
/// Prioridad de audio profesional para el hilo actual.
pub fn realtime() {
    let mut i = 0;
    unsafe { let _ = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut i); }
}
/// Windows 11 frena los programas minimizados; en audio eso son cortes. Se pide que no lo haga.
pub fn no_throttle() {
    let s = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0,
    };
    unsafe {
        let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, &s as *const _ as *const _, size_of_val(&s) as u32);
        let _ = SetPriorityClass(GetCurrentProcess(), ABOVE_NORMAL_PRIORITY_CLASS);
    }
}
pub fn keep_awake(on: bool) {
    // El ajuste pertenece al hilo que lo pide: se mantiene uno fijo para eso.
    use std::sync::{mpsc, OnceLock};
    static T: OnceLock<mpsc::Sender<bool>> = OnceLock::new();
    let t = T.get_or_init(|| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || for on in rx {
            unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }); }
        });
        tx
    });
    let _ = t.send(on);
}

// ---------- procesos ----------

struct Proc { pid: u32, parent: u32, exe: String }
fn procs() -> Vec<Proc> {
    let mut v = vec![];
    unsafe {
        let Ok(h) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(h, &mut e).is_ok();
        while ok {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(260);
            v.push(Proc { pid: e.th32ProcessID, parent: e.th32ParentProcessID, exe: String::from_utf16_lossy(&e.szExeFile[..n]) });
            ok = Process32NextW(h, &mut e).is_ok();
        }
        let _ = CloseHandle(h);
    }
    v
}
/// Proceso principal de un programa. Navegadores y Discord suenan desde un proceso hijo, así que
/// hay que capturar el árbol entero desde arriba.
fn root(exe: &str) -> Option<u32> {
    let v = procs();
    let mine: HashSet<u32> = v.iter().filter(|p| p.exe.eq_ignore_ascii_case(exe)).map(|p| p.pid).collect();
    let mut tops: Vec<u32> = v.iter().filter(|p| mine.contains(&p.pid) && !mine.contains(&p.parent)).map(|p| p.pid).collect();
    if tops.len() > 1 {
        // Varias copias abiertas: se prefiere la que tiene sonido.
        let up: HashMap<u32, u32> = v.iter().map(|p| (p.pid, p.parent)).collect();
        let sounding: HashSet<u32> = sessions().iter().filter(|s| s.exe.eq_ignore_ascii_case(exe)).map(|s| {
            let mut p = s.pid;
            for _ in 0..32 { match up.get(&p) { Some(q) if mine.contains(q) => p = *q, _ => break } }
            p
        }).collect();
        if let Some(t) = tops.iter().find(|t| sounding.contains(t)) { return Some(*t); }
    }
    tops.pop()
}
fn alive(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut c = 0;
        let r = GetExitCodeProcess(h, &mut c).is_ok() && c == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(h);
        r
    }
}

// ---------- volumen por programa ----------

struct Session { pid: u32, exe: String, vol: ISimpleAudioVolume, on: bool }
fn sessions() -> Vec<Session> {
    com();
    let mut out = vec![];
    let me = std::process::id();
    let names: HashMap<u32, String> = procs().into_iter().map(|p| (p.pid, p.exe)).collect();
    let _ = (|| -> windows::core::Result<()> { unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let col = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..col.GetCount()? {
            let Ok(m) = col.Item(d).and_then(|x| x.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)) else { continue };
            let Ok(l) = m.GetSessionEnumerator() else { continue };
            for i in 0..l.GetCount()? {
                let Ok(c) = l.GetSession(i).and_then(|c| c.cast::<IAudioSessionControl2>()) else { continue };
                let pid = c.GetProcessId().unwrap_or(0);
                if pid == 0 || pid == me { continue; }
                let (Some(exe), Ok(vol)) = (names.get(&pid), c.cast::<ISimpleAudioVolume>()) else { continue };
                let on = c.GetState().is_ok_and(|s| s == AudioSessionStateActive);
                out.push(Session { pid, exe: exe.clone(), vol, on });
            }
        }
        Ok(())
    } })();
    out
}
pub fn set_app(exe: &str, vol: Option<f32>, mute: Option<bool>) -> R<()> {
    let mut n = 0;
    // Con 0 no llegaría nada a la grabación; al 1 % apenas se oye y se puede compensar.
    let vol = vol.map(|v| v.max(0.01));
    for s in sessions().iter().filter(|s| s.exe.eq_ignore_ascii_case(exe)) {
        unsafe {
            if let Some(v) = vol { s.vol.SetMasterVolume(v, std::ptr::null()).map_err(txt)?; }
            if let Some(m) = mute { s.vol.SetMute(m, std::ptr::null()).map_err(txt)?; }
        }
        n += 1;
    }
    if n == 0 { Err(format!("{exe} no está sonando")) } else { Ok(()) }
}

/// Windows aplica el volumen de cada programa antes de que se pueda capturar. Esto lo deshace para
/// que bajar lo que oyes no baje lo que se graba.
fn undo(vol: f32, mute: bool) -> f32 { if mute || vol < 0.005 { 1.0 } else { 1.0 / vol.min(1.0) } }
struct Undo { gain: Arc<AtomicU32>, quit: Arc<AtomicBool>, now: f32 }
impl Undo {
    fn new(exe: String) -> Undo {
        let u = Undo { gain: Arc::new(AtomicU32::new(1f32.to_bits())), quit: Arc::default(), now: 1.0 };
        let (g, q) = (u.gain.clone(), u.quit.clone());
        std::thread::spawn(move || {
            com();
            let (mut mine, mut seen): (Vec<Session>, Option<Instant>) = (vec![], None);
            while !q.load(Relaxed) {
                if seen.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
                    mine = sessions().into_iter().filter(|s| s.exe.eq_ignore_ascii_case(&exe)).collect();
                    seen = Some(Instant::now());
                }
                if let Some(s) = mine.iter().find(|s| s.on).or(mine.first()) {
                    if let (Ok(v), Ok(m)) = unsafe { (s.vol.GetMasterVolume(), s.vol.GetMute()) } { g.store(undo(v, m.as_bool()).to_bits(), Relaxed); }
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
        u
    }
    fn apply(&mut self, x: &mut [Fr]) {
        let to = f32::from_bits(self.gain.load(Relaxed));
        for f in x { self.now += (to - self.now) * 0.003; f[0] *= self.now; f[1] *= self.now; }
    }
}
impl Drop for Undo { fn drop(&mut self) { self.quit.store(true, Relaxed); } }

/// ¿Baja Windows los demás programas durante las llamadas? Es lo que hace si no se ha cambiado.
fn ducks() -> bool {
    use windows::Win32::System::Registry::*;
    let (mut v, mut n) = (1u32, 4u32);
    let _ = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Multimedia\\Audio"), w!("UserDuckingPreference"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut n)) };
    v != 3
}
pub fn open_calls() { unsafe { ShellExecuteW(None, w!("open"), w!("control.exe"), w!("mmsys.cpl,,3"), PCWSTR::null(), SW_SHOWNORMAL); } }

pub fn scan() -> Value {
    com();
    let list = |d: Direction| {
        let mut v = vec![json!({"id": "", "name": "Predeterminado de Windows"})];
        if let Ok(c) = DeviceEnumerator::new().and_then(|e| e.get_device_collection(d)) {
            for i in 0..c.get_nbr_devices().unwrap_or(0) {
                if let Ok(x) = c.get_device_at_index(i) {
                    if let (Ok(id), Ok(name)) = (x.get_id(), x.get_friendlyname()) { v.push(json!({"id": id, "name": name})); }
                }
            }
        }
        v
    };
    let mut apps: Vec<(String, f32, bool, bool)> = vec![];
    for s in sessions() {
        let (vol, mute) = unsafe { (s.vol.GetMasterVolume().unwrap_or(1.0), s.vol.GetMute().is_ok_and(|b| b.as_bool())) };
        match apps.iter_mut().find(|a| a.0.eq_ignore_ascii_case(&s.exe)) {
            Some(a) => { a.3 |= s.on; if s.on { (a.1, a.2) = (vol, mute); } }
            None => apps.push((s.exe, vol, mute, s.on)),
        }
    }
    apps.sort_by_key(|a| a.0.to_lowercase());
    json!({"duck": ducks(), "ins": list(Direction::Capture), "outs": list(Direction::Render), "apps": apps.iter().map(|a| {
        let mut t = a.0.strip_suffix(".exe").unwrap_or(&a.0).chars();
        let title: String = t.next().into_iter().flat_map(char::to_uppercase).chain(t).collect();
        json!({"exe": a.0, "title": title, "vol": a.1, "mute": a.2, "on": a.3})
    }).collect::<Vec<_>>()})
}

// ---------- audio ----------

fn fmt() -> WaveFormat { WaveFormat::new(32, 32, SampleType::Float, SR, 2, None) }
const MODE: StreamMode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 };

fn bytes(b: &[u8], out: &mut Vec<Fr>) {
    out.clear();
    out.extend(b.chunks_exact(8).map(|c| [f32::from_le_bytes(c[..4].try_into().unwrap()), f32::from_le_bytes(c[4..].try_into().unwrap())]));
}
fn device(id: &str, d: Direction) -> R<(wasapi::Device, String)> {
    let e = DeviceEnumerator::new().map_err(txt)?;
    let dev = if id.is_empty() { e.get_default_device(d) } else { e.get_device(id) }.map_err(txt)?;
    let real = dev.get_id().map_err(txt)?;
    Ok((dev, real))
}
/// ¿Ha cambiado el usuario el dispositivo predeterminado?
fn moved(id: &str, real: &str, d: Direction) -> bool {
    id.is_empty() && DeviceEnumerator::new().and_then(|e| e.get_default_device(d)).and_then(|x| x.get_id()).is_ok_and(|n| n != real)
}

pub fn capture(src: &Source, push: &mut dyn FnMut(&[Fr]), stop: &dyn Fn() -> bool, up: &dyn Fn()) -> R<()> {
    com();
    let (mut mic, mut watch, mut level) = (None, None, None);
    let mut c = match src {
        Source::Mic { device: id } => {
            let (d, real) = device(id, Direction::Capture)?;
            let c = d.get_iaudioclient().map_err(txt)?;
            mic = Some((id.clone(), real));
            c
        }
        Source::App { exe } => {
            let pid = root(exe).ok_or_else(|| format!("Esperando a que abras {exe}"))?;
            watch = Some((pid, exe.clone(), true));
            level = Some(Undo::new(exe.clone()));
            AudioClient::new_application_loopback_client(pid, true).join().map_err(txt)?
        }
        Source::Pc { except } => {
            let p = if except.is_empty() { None } else { root(except) };
            watch = Some((p.unwrap_or(0), except.clone(), false));
            AudioClient::new_application_loopback_client(p.unwrap_or(std::process::id()), false).join().map_err(txt)?
        }
        Source::Nada => return Err("Sin origen".into()),
    };
    c.initialize_client(&fmt(), Direction::Capture, MODE, None).map_err(txt)?;
    let ev = c.set_get_eventhandle().map_err(txt)?;
    let cap = c.get_audiocaptureclient().map_err(txt)?;
    c.start_stream().map_err(txt)?;
    realtime();
    up();
    let (mut raw, mut fr) = (vec![0u8; 48_000 * 8], Vec::with_capacity(48_000));
    let (mut heard, mut check) = (Instant::now(), Instant::now());
    while !stop() {
        let _ = ev.wait_for_event(100);
        while let Some(n) = cap.get_next_packet_size().map_err(txt)?.filter(|n| *n > 0) {
            if raw.len() < n as usize * 8 { raw.resize(n as usize * 8, 0); }
            let (n, _) = cap.read_from_device(&mut raw).map_err(txt)?;
            bytes(&raw[..n as usize * 8], &mut fr);
            if let Some(l) = &mut level { l.apply(&mut fr); }
            push(&fr);
            heard = Instant::now();
        }
        if check.elapsed() > Duration::from_secs(1) {
            check = Instant::now();
            if let Some((id, real)) = &mic {
                // Un micrófono entrega datos siempre, aunque haya silencio. Si no, se ha colgado.
                if heard.elapsed() > Duration::from_secs(2) { return Err("El micrófono ha dejado de responder; reabriendo".into()); }
                if moved(id, real, Direction::Capture) { return Err("Cambiando al nuevo micrófono predeterminado".into()); }
            }
            if let Some((pid, exe, is_app)) = &watch {
                if *is_app && !alive(*pid) { return Err(format!("Esperando a que abras {exe}")); }
                if !is_app && !exe.is_empty() && (*pid == 0 || !alive(*pid)) && root(exe).is_some_and(|p| p != *pid) { return Err(format!("{exe} se ha abierto; excluyéndolo")); }
            }
        }
    }
    let _ = c.stop_stream();
    Ok(())
}

pub fn render(id: &str, pull: &mut dyn FnMut(&mut [Fr]), stop: &dyn Fn() -> bool, up: &dyn Fn()) -> R<()> {
    com();
    let (d, real) = device(id, Direction::Render)?;
    let mut c = d.get_iaudioclient().map_err(txt)?;
    c.initialize_client(&fmt(), Direction::Render, MODE, None).map_err(txt)?;
    let ev = c.set_get_eventhandle().map_err(txt)?;
    let rc = c.get_audiorenderclient().map_err(txt)?;
    let size = c.get_buffer_size().map_err(txt)? as usize;
    rc.write_to_device(&vec![0u8; size * 8], None).map_err(txt)?;
    c.start_stream().map_err(txt)?;
    realtime();
    up();
    let (mut fr, mut raw) = (vec![[0.0f32; 2]; size], Vec::with_capacity(size * 8));
    let (mut asked, mut check) = (Instant::now(), Instant::now());
    while !stop() {
        let _ = ev.wait_for_event(100);
        let n = c.get_available_space_in_frames().map_err(txt)? as usize;
        if n > 0 {
            pull(&mut fr[..n]);
            raw.clear();
            for f in &fr[..n] { raw.extend(f[0].to_le_bytes()); raw.extend(f[1].to_le_bytes()); }
            rc.write_to_device(&raw, None).map_err(txt)?;
            asked = Instant::now();
        } else if asked.elapsed() > Duration::from_secs(2) {
            return Err("La salida ha dejado de responder; reabriendo".into());
        }
        if check.elapsed() > Duration::from_secs(1) {
            check = Instant::now();
            if moved(id, &real, Direction::Render) { return Err("Cambiando a la nueva salida predeterminada".into()); }
        }
    }
    let _ = c.stop_stream();
    Ok(())
}

// ---------- varios ----------

pub fn music_dir() -> PathBuf {
    unsafe {
        SHGetKnownFolderPath(&FOLDERID_Music, KF_FLAG_DEFAULT, None).ok().and_then(|p| {
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }).map(PathBuf::from).unwrap_or_else(crate::store::base)
    }
}
pub fn now() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
pub fn open(what: &str) {
    com();
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(what), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}
pub fn message(m: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(m), w!("Mixer Zaza"), MB_OK | MB_ICONINFORMATION); }
}
/// Falso si ya hay otra copia abierta; en ese caso la trae al frente.
pub fn only_one() -> bool {
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\MixerZaza"));
        let dup = windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
        std::mem::forget(h);
        if dup {
            if let Ok(w) = FindWindowW(PCWSTR::null(), w!("Mixer Zaza")) { let _ = ShowWindow(w, SW_RESTORE); let _ = SetForegroundWindow(w); }
        }
        !dup
    }
}

fn parse(s: &str) -> Option<(HOT_KEY_MODIFIERS, u32)> {
    let mut m = MOD_NOREPEAT;
    let mut k = None;
    for p in s.split('+').map(|p| p.trim().to_uppercase()) {
        match p.as_str() {
            "CTRL" => m |= MOD_CONTROL,
            "ALT" => m |= MOD_ALT,
            "SHIFT" | "MAYÚS" => m |= MOD_SHIFT,
            "WIN" => m |= MOD_WIN,
            p if p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric() => k = Some(p.as_bytes()[0] as u32),
            p => {
                let n: u32 = p.strip_prefix("NUM").or_else(|| p.strip_prefix('F'))?.parse().ok()?;
                k = Some(if p.starts_with("NUM") && n < 10 { VK_NUMPAD0.0 as u32 + n } else if (1..=24).contains(&n) { VK_F1.0 as u32 + n - 1 } else { return None });
            }
        }
    }
    // Una letra sola dejaría de funcionar en todo Windows: exige un modificador o una tecla F/Num.
    let k = k?;
    if m == MOD_NOREPEAT && k < VK_NUMPAD0.0 as u32 { return None; }
    Some((m, k))
}
/// Atajos globales. Bloquea el hilo.
pub fn hotkeys(rx: Receiver<Vec<Hotkey>>, hit: impl Fn(&str), bad: impl Fn(String)) {
    let mut cur: Vec<Hotkey> = vec![];
    let none: Option<HWND> = None;
    loop {
        match rx.try_recv() {
            Err(TryRecvError::Disconnected) => return,
            Err(TryRecvError::Empty) => {}
            Ok(n) => unsafe {
                for i in 0..cur.len() { let _ = UnregisterHotKey(none, i as i32 + 1); }
                for (i, h) in n.iter().enumerate().filter(|h| !h.1.keys.is_empty()) {
                    let ok = parse(&h.keys).is_some_and(|(m, k)| RegisterHotKey(none, i as i32 + 1, m, k).is_ok());
                    if !ok { bad(format!("El atajo {} no es válido o ya lo usa otro programa", h.keys)); }
                }
                cur = n;
            },
        }
        let mut m = MSG::default();
        while unsafe { PeekMessageW(&mut m, none, 0, 0, PM_REMOVE) }.as_bool() {
            if m.message == WM_HOTKEY {
                if let Some(h) = cur.get(m.wParam.0.wrapping_sub(1)) { hit(&h.action); }
            }
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn volumen_compensado() { assert_eq!(super::undo(0.25, false), 4.0); assert_eq!(super::undo(0.0, false), 1.0); assert_eq!(super::undo(0.5, true), 1.0); }
    #[test]
    fn atajos() {
        assert!(super::parse("Ctrl+Alt+M").is_some());
        assert!(super::parse("F9").is_some() && super::parse("Num5").is_some());
        assert!(super::parse("M").is_none() && super::parse("Ctrl").is_none() && super::parse("Ctrl+Ñ").is_none());
    }
}
