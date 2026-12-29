//! Jembatan tipis Rust ↔ QML: satu objek dengan keadaan JSON dan satu fungsi perintah.

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use openklip_core::engine::Engine;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

pub static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, state_json, cxx_name = "stateJson")]
        type Backend = super::BackendRust;

        /// Jalankan perintah; hasilnya `{"ok":data}` atau `{"error":"pesan"}`.
        #[qinvokable]
        fn call(self: &Backend, name: &QString, args: &QString) -> QString;

        /// Perintah yang menunggu jaringan; jawabannya datang lewat `replied`.
        #[qinvokable]
        fn request(self: &Backend, id: i32, name: &QString, args: &QString);

        #[qsignal]
        fn replied(self: Pin<&mut Backend>, id: i32, result: QString);
    }

    impl cxx_qt::Threading for Backend {}
    impl cxx_qt::Initialize for Backend {}
}

#[derive(Default)]
pub struct BackendRust {
    state_json: QString,
}

fn wrap(r: Option<anyhow::Result<serde_json::Value>>) -> QString {
    let v = match r {
        Some(Ok(v)) => serde_json::json!({ "ok": v }),
        Some(Err(e)) => serde_json::json!({"error": format!("{e:#}")}),
        None => serde_json::json!({"error": "mesin belum siap"}),
    };
    QString::from(&v.to_string())
}

impl qobject::Backend {
    pub fn call(&self, name: &QString, args: &QString) -> QString {
        let a = serde_json::from_str(&args.to_string()).unwrap_or_default();
        wrap(ENGINE.get().map(|e| e.call(&name.to_string(), &a)))
    }

    pub fn request(&self, id: i32, name: &QString, args: &QString) {
        let a = serde_json::from_str(&args.to_string()).unwrap_or_default();
        let t = self.qt_thread();
        if let Some(e) = ENGINE.get() {
            e.request(&name.to_string(), a, move |r| {
                let _ = t.queue(move |b| b.replied(id, wrap(Some(r))));
            });
        }
    }
}

impl cxx_qt::Initialize for qobject::Backend {
    fn initialize(mut self: Pin<&mut Self>) {
        let Some(e) = ENGINE.get() else { return };
        if let Ok(v) = e.snapshot() {
            self.as_mut().rust_mut().state_json = QString::from(&v.to_string());
        }
        let t = self.qt_thread();
        e.on_change(move |s| {
            let _ = t.queue(move |mut b| b.as_mut().set_state_json(QString::from(&s)));
        });
    }
}
