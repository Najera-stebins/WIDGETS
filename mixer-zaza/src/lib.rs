pub mod app;
pub mod drift;
pub mod fx;
pub mod mixer;
pub mod model;
pub mod recorder;
pub mod server;
pub mod spectral;
pub mod store;
pub mod streams;
pub mod voices;

#[cfg(windows)]
#[path = "win.rs"]
pub mod backend;
#[cfg(not(windows))]
#[path = "sim.rs"]
pub mod backend;

/// Una muestra estéreo.
pub type Fr = [f32; 2];
/// Todo el motor trabaja a esta frecuencia; Windows convierte la de cada dispositivo.
pub const SR: usize = 48_000;
/// Bloque de mezcla: 5 ms.
pub const BLOCK: usize = 240;

pub fn db(x: f32) -> f32 {
    if x <= -60.0 { 0.0 } else { 10f32.powf(x / 20.0) }
}
pub fn to_db(x: f32) -> f32 {
    20.0 * x.max(1e-6).log10()
}
