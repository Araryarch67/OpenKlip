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
        #[qproperty(bool, over_max, cxx_name = "overMax")]
        type Backend = super::BackendRust;

        /// Jalankan perintah; hasilnya `{"ok":data}` atau `{"error":"pesan"}`.
        #[qinvokable]
        fn call(self: &Backend, name: &QString, args: &QString) -> QString;

        /// Perintah yang menunggu jaringan; jawabannya datang lewat `replied`.
        #[qinvokable]
        fn request(self: &Backend, id: i32, name: &QString, args: &QString);

        /// Desktop ini memakai title bar, jadi OpenKlip menggantinya dengan buatan sendiri.
        #[qinvokable]
        #[cxx_name = "ownBar"]
        fn own_bar(self: &Backend) -> bool;

        /// Lepas title bar bawaan Windows dari jendela utama; di sistem lain tidak melakukan apa-apa.
        #[qinvokable]
        fn frame(self: Pin<&mut Backend>, bar: i32, button: i32, edge: i32) -> bool;

        #[qsignal]
        fn replied(self: Pin<&mut Backend>, id: i32, result: QString);
    }

    impl cxx_qt::Threading for Backend {}
    impl cxx_qt::Initialize for Backend {}
}

#[derive(Default)]
pub struct BackendRust {
    state_json: QString,
    over_max: bool,
}

/// Desktop Linux yang jendelanya bertitle bar. Tiling seperti Hyprland dan Sway tidak punya, dan yang tidak dikenal dibiarkan memakai bawaannya.
fn has_bar(desktop: &str) -> bool {
    desktop.to_lowercase().split([':', ';', '-']).any(|d| ["kde", "gnome", "xfce", "cinnamon", "mate", "unity", "budgie", "pantheon", "lxqt", "lxde", "deepin", "dde", "cosmic"].contains(&d))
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

    pub fn own_bar(&self) -> bool {
        cfg!(windows) || cfg!(target_os = "linux") && has_bar(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
    }

    #[cfg(windows)]
    pub fn frame(self: Pin<&mut Self>, bar: i32, button: i32, edge: i32) -> bool {
        let t = self.qt_thread();
        crate::jendela::attach(bar, button, edge, move |on| {
            let _ = t.queue(move |b| b.set_over_max(on));
        })
    }

    #[cfg(not(windows))]
    pub fn frame(self: Pin<&mut Self>, _: i32, _: i32, _: i32) -> bool {
        false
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

#[cfg(test)]
mod tests {
    #[test]
    fn only_desktops_with_a_title_bar() {
        for d in ["KDE", "GNOME", "ubuntu:GNOME", "X-Cinnamon", "XFCE", "Budgie:GNOME"] {
            assert!(super::has_bar(d), "{d}");
        }
        for d in ["", "Hyprland", "sway", "niri", "i3"] {
            assert!(!super::has_bar(d), "{d}");
        }
    }
}
