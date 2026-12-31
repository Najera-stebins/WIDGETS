#![cfg_attr(windows, windows_subsystem = "windows")]
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::channel;
use std::time::Duration;
use zaza::{app::App, backend, server, store};

fn main() {
    let headless = std::env::args().any(|a| a == "--sin-ventana");
    std::panic::set_hook(Box::new(|p| store::log(&format!("Error interno: {p}"))));
    #[cfg(windows)]
    {
        if !headless && !backend::only_one() { return; }
        backend::no_throttle();
    }
    store::log(&format!("Inicio, versión {}", env!("CARGO_PKG_VERSION")));
    let app = App::start();
    let url = match server::start(app.clone()) {
        Ok(u) => u,
        Err(e) => {
            store::log(&e);
            #[cfg(windows)]
            backend::message(&e);
            std::process::exit(1);
        }
    };
    let (tx, rx) = channel();
    let (a, b) = (app.clone(), app.clone());
    std::thread::spawn(move || backend::hotkeys(rx, |k| if let Err(e) = a.action(k) { a.say(e) }, |e| b.say(e)));
    let a = app.clone();
    std::thread::spawn(move || {
        let mut last = None;
        while !a.quit.load(Relaxed) {
            let h = a.cfg.lock().unwrap().hotkeys.clone();
            if last.as_ref() != Some(&h) { let _ = tx.send(h.clone()); last = Some(h); }
            std::thread::sleep(Duration::from_millis(300));
        }
    });

    if headless || cfg!(not(windows)) {
        println!("{url}");
        loop { std::thread::sleep(Duration::from_secs(3600)); }
    }
    #[cfg(windows)]
    window(app, url);
}

#[cfg(windows)]
fn window(app: std::sync::Arc<App>, url: String) {
    use tao::dpi::LogicalSize;
    use tao::event::{Event, WindowEvent};
    use tao::event_loop::{ControlFlow, EventLoop};
    use tao::window::WindowBuilder;
    let el = EventLoop::new();
    let w = WindowBuilder::new().with_title("Mixer Zaza").with_inner_size(LogicalSize::new(1320.0, 800.0))
        .with_min_inner_size(LogicalSize::new(760.0, 520.0)).build(&el).expect("ventana");
    let home = url.split("/?").next().unwrap_or("").to_string();
    let mut ctx = wry::WebContext::new(Some(store::base().join("ventana")));
    let view = wry::WebViewBuilder::new_with_web_context(&mut ctx).with_url(&url).with_background_color((10, 10, 10, 255))
        .with_navigation_handler(move |u| u.starts_with(&home) || u == "about:blank").build(&w);
    if let Err(e) = &view {
        // Sin el componente WebView2 se usa el navegador: el audio funciona igual.
        store::log(&format!("Sin ventana propia: {e}"));
        backend::open(&url);
        backend::message("La ventana se ha abierto en tu navegador. Cierra este mensaje para salir de Mixer Zaza.");
        app.close();
        std::process::exit(0);
    }
    el.run(move |ev, _, cf| {
        *cf = ControlFlow::Wait;
        let _keep = &view;
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = ev {
            app.close();
            *cf = ControlFlow::Exit;
        }
    });
}
