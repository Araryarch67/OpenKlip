#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

fn main() {
    // Satu berkas untuk semuanya: AppImage hanya punya satu pintu masuk.
    let service = match std::env::args().nth(1).as_deref() {
        Some("mcp") => Some(openklip_core::mcp_server::serve()),
        Some("layanan") => Some(openklip_core::remote::service()),
        _ => None,
    };
    if let Some(r) = service {
        if let Err(e) = r {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        return;
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "openklip=info,openklip_core=info".into()))
        .init();
    // Dibuka lagi saat masih bekerja di latar: cukup munculkan jendelanya.
    if openklip_core::remote::show() {
        return;
    }
    match openklip_core::engine::Engine::start() {
        Ok(e) => {
            if let Err(x) = openklip_core::remote::serve(e.clone(), "aplikasi") {
                tracing::warn!("sambungan MCP tidak aktif: {x:#}");
            }
            let _ = bridge::ENGINE.set(e);
        }
        Err(e) => {
            eprintln!("OpenKlip tidak bisa dibuka: {e:#}");
            std::process::exit(1);
        }
    }
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/openklip/qml/main.qml"));
    }
    let code = app.as_mut().map(|a| a.exec()).unwrap_or(1);
    // QtMultimedia harus dibongkar sebelum proses keluar.
    drop(engine);
    drop(app);
    std::process::exit(code);
}
