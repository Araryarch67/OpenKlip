//! Pintu lokal ke mesin yang sedang berjalan, dipakai server MCP.
//!
//! Aplikasi (atau layanan tanpa jendela) mendengarkan di 127.0.0.1 dan menulis port serta token acak
//! ke `jembatan.json` di folder data. Tiap permintaan satu baris JSON yang wajib membawa token itu.

use crate::engine::Engine;
use crate::{paths, proc};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const MAX: u64 = 8 << 20;

/// Nama aplikasi AI yang memakai proses ini, untuk catatan di layar pengguna.
pub static BY: std::sync::OnceLock<String> = std::sync::OnceLock::new();

fn file() -> PathBuf {
    paths::data_dir().join("jembatan.json")
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// Kelompok perintah yang diteruskan ke OpenPost dan menunggu jaringan.
fn social(name: &str) -> bool {
    matches!(name.split('.').next(), Some("posts" | "slots" | "inbox" | "analytics" | "ideas" | "media" | "links" | "notifications")) || name == "photo.process"
}

pub fn run(e: &Arc<Engine>, name: &str, a: Value) -> Result<Value> {
    if !social(name) {
        return e.call(name, &a);
    }
    let (tx, rx) = mpsc::channel();
    e.request(name, a, move |r| {
        let _ = tx.send(r);
    });
    rx.recv().context("mesin berhenti")?
}

fn write_private(v: &Value) -> Result<()> {
    let tmp = file().with_extension("baru");
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(&tmp)?.write_all(v.to_string().as_bytes())?;
    std::fs::rename(&tmp, file())?;
    Ok(())
}

pub struct Door {
    last: Arc<AtomicI64>,
}

impl Door {
    pub fn idle(&self) -> i64 {
        now() - self.last.load(Ordering::Relaxed)
    }
}

/// Mulai mendengarkan. `kind`: `aplikasi` atau `layanan`; hanya layanan yang bisa diminta berhenti.
pub fn serve(e: Arc<Engine>, kind: &'static str) -> Result<Door> {
    let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    write_private(&json!({"port":l.local_addr()?.port(),"token":token,"kind":kind}))?;
    let last = Arc::new(AtomicI64::new(now()));
    let seen = last.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let (e, token, seen) = (e.clone(), token.clone(), seen.clone());
            std::thread::spawn(move || {
                let _ = answer(c, &e, &token, &seen, kind);
            });
        }
    });
    Ok(Door { last })
}

fn answer(c: TcpStream, e: &Arc<Engine>, token: &str, seen: &AtomicI64, kind: &str) -> Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    BufReader::new(c.try_clone()?.take(MAX)).read_line(&mut line)?;
    let v: Value = serde_json::from_str(&line)?;
    // Tanpa token yang benar sambungan ditutup begitu saja.
    if v["token"].as_str() != Some(token) {
        return Ok(());
    }
    seen.store(now(), Ordering::Relaxed);
    let r = match v["op"].as_str() {
        Some("snapshot") => e.snapshot(),
        Some("call") => {
            let name = v["name"].as_str().unwrap_or("");
            let r = run(e, name, v["args"].clone());
            if let Err(x) = crate::agent::note(&e.db(), v["by"].as_str().unwrap_or("Agent"), name, r.as_ref().err().map(|x| format!("{x:#}"))) {
                tracing::warn!("catatan agent: {x:#}");
            }
            r
        }
        Some("show") if kind != "layanan" => {
            e.raise();
            Ok(Value::Null)
        }
        Some("quit") if kind != "layanan" => Err(anyhow::anyhow!("sudah terbuka di jendela lain")),
        Some("quit") if e.busy() => Err(anyhow::anyhow!("OpenKlip sedang mengerjakan tugas dari aplikasi AI di latar. Tunggu sampai selesai, lalu buka lagi.")),
        Some("quit") => {
            writeln!(&c, "{}", json!({"ok":null}))?;
            let _ = std::fs::remove_file(file());
            std::process::exit(0);
        }
        _ => Err(anyhow::anyhow!("permintaan tidak dikenal")),
    };
    let out = match r {
        Ok(v) => json!({"ok":v}),
        Err(x) => json!({"error":format!("{x:#}")}),
    };
    writeln!(&c, "{out}")?;
    seen.store(now(), Ordering::Relaxed);
    Ok(())
}

/// Galat sambungan (mesin tidak berjalan) dibedakan dari galat perintah.
pub enum Reply {
    Down,
    Done(Result<Value>),
}

pub fn ask(op: &str, name: &str, args: &Value) -> Reply {
    let go = || -> Result<Value> {
        let b: Value = serde_json::from_slice(&std::fs::read(file())?)?;
        let port = b["port"].as_u64().context("port")? as u16;
        let c = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(2))?;
        c.set_read_timeout(Some(Duration::from_secs(1800)))?;
        writeln!(&c, "{}", json!({"token":b["token"],"op":op,"name":name,"args":args,"by":BY.get()}))?;
        let mut s = String::new();
        BufReader::new(c).read_line(&mut s)?;
        Ok(serde_json::from_str(&s)?)
    };
    match go() {
        Err(_) => Reply::Down,
        Ok(v) => Reply::Done(match v["error"].as_str() {
            Some(e) => Err(anyhow::anyhow!("{e}")),
            None => Ok(v["ok"].clone()),
        }),
    }
}

/// Tampilkan jendela aplikasi yang sudah berjalan. `false` bila belum ada.
pub fn show() -> bool {
    matches!(ask("show", "", &Value::Null), Reply::Done(Ok(_)))
}

/// Tunggu OpenKlip lain benar-benar berhenti, dipakai setelah pembaruan.
pub fn wait_closed(limit: Duration) {
    let t = Instant::now();
    if let Ok(l) = std::fs::File::create(paths::data_dir().join("openklip.lock")) {
        while l.try_lock().is_err() && t.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Minta layanan latar berhenti supaya aplikasi bisa dibuka.
pub fn take_over() -> Result<()> {
    match ask("quit", "", &Value::Null) {
        Reply::Down => Ok(()),
        Reply::Done(r) => r.map(|_| ()),
    }
}

/// Mesin tanpa jendela untuk MCP; berhenti sendiri setelah lama tidak dipakai dan tidak ada post yang menunggu.
pub fn service() -> Result<()> {
    let e = Engine::start_quiet()?;
    let door = serve(e.clone(), "layanan")?;
    loop {
        std::thread::sleep(Duration::from_secs(5));
        if door.idle() > 600 && !e.busy() && !e.posts_waiting() {
            let _ = std::fs::remove_file(file());
            std::process::exit(0);
        }
    }
}

/// Berkas AppImage yang dibuka pengguna; isinya sendiri hanya terpasang selama aplikasi berjalan.
pub fn appimage() -> Option<PathBuf> {
    std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| cfg!(target_os = "linux") && p.is_file())
}

/// Pastikan ada mesin yang berjalan; bila tidak ada, layanan latar dinyalakan.
pub fn ensure() -> Result<()> {
    if let Reply::Done(_) = ask("snapshot", "", &Value::Null) {
        return Ok(());
    }
    let dir = paths::data_dir();
    std::fs::create_dir_all(&dir)?;
    let log = dir.join("layanan.log");
    let mut c = proc::cmd(&appimage().map_or_else(std::env::current_exe, Ok)?.to_string_lossy()).into_std();
    #[cfg(unix)]
    {
        // Grup sendiri: menutup Claude atau Codex tidak memutus render yang sedang berjalan.
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    let mut child = c.arg("layanan").stdout(std::process::Stdio::null()).stderr(std::fs::File::create(&log)?).spawn()?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(200));
        if let Reply::Done(_) = ask("snapshot", "", &Value::Null) {
            return Ok(());
        }
        if child.try_wait()?.is_some() {
            let s = std::fs::read_to_string(&log).unwrap_or_default();
            bail!("OpenKlip tidak bisa dinyalakan: {}", s.lines().last().unwrap_or("tidak ada keterangan"));
        }
    }
    bail!("OpenKlip belum siap, coba lagi sebentar")
}
