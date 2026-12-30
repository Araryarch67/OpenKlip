use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};

fn main() {
    // Semua berkas di `qml/` masuk modul; singleton ditandai `pragma Singleton`.
    println!("cargo::rerun-if-changed=qml");
    let mut names: Vec<_> = std::fs::read_dir("qml").unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "qml")).collect();
    names.sort();
    let files = names.into_iter().map(|p| {
        let single = std::fs::read_to_string(&p).unwrap().starts_with("pragma Singleton");
        QmlFile::from(p).singleton(single)
    });
    CxxQtBuilder::new_qml_module(QmlModule::new("openklip").qml_files(files))
        .qt_module("Quick")
        .qt_module("QuickControls2")
        .files(["src/bridge.rs"])
        .build();
    // Ikon dan keterangan berkas `openklip.exe`.
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("../../packaging/openklip.ico")
        .set("ProductName", "OpenKlip")
        .set("FileDescription", "OpenKlip")
        .compile()
        .unwrap();
}
