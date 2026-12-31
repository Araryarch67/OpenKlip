//! Alat baris perintah untuk menguji tanpa jendela.

use anyhow::{Context, Result, bail};
use openklip_core::db::Db;
use openklip_core::discovery::Discovery;
use openklip_core::{engine::Engine, paths, pipeline};
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const HELP: &str = "openklip-cli <perintah>\n\
  sekali                         jalankan satu putaran\n\
  manual <video> <timestamp>     buat klip manual\n\
  url <alamat> [menit]           buat klip dari satu video YouTube yang boleh kamu pakai\n\
  panjang <id> <id> ...          gabungkan klip jadi video panjang landscape\n\
  impor <berkas>                 impor riwayat EtaKlip\n\
  cocokkan <data.json>           bandingkan urutan kandidat dengan data uji EtaKlip\n\
  pasang <alat>                  pasang alat: ytdlp, whisper, skills\n\
  status                         tampilkan keadaan aplikasi (JSON)\n\
  mcp                            server MCP untuk Claude, Codex, dan sejenisnya";

fn main() -> Result<()> {
    tracing_subscriber::fmt().with_writer(std::io::stderr).init();
    let a: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| a.get(i).cloned().context(HELP);
    match a.first().map(String::as_str) {
        Some("sekali") => job("run.now", json!({})),
        Some("manual") => job("clip.manual", json!({"path":std::path::absolute(arg(1)?)?,"at":arg(2)?})),
        Some("url") => job("clip.url", json!({"url":arg(1)?,"at":a.get(2).cloned().unwrap_or_default(),"allowed":true})),
        Some("panjang") => job("clip.long", json!({"clips":a[1..].iter().map(|x| x.parse::<i64>()).collect::<Result<Vec<_>, _>>().context("tulis nomor klipnya")?})),
        Some("pasang") => {
            let (e, id) = (Engine::start()?, arg(1)?);
            e.call("tools.install", &json!({"id":id}))?;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let s = e.snapshot()?;
                if let Some(n) = s["notices"].as_array().and_then(|l| l.last()) {
                    println!("{}", n["text"].as_str().unwrap_or(""));
                    return Ok(());
                }
            }
        }
        Some("impor") => {
            println!("{}", Engine::start()?.call("history.import", &json!({"path":arg(1)?}))?["message"].as_str().unwrap_or(""));
            Ok(())
        }
        Some("status") => {
            println!("{}", serde_json::to_string_pretty(&Engine::start()?.snapshot()?)?);
            Ok(())
        }
        Some("mcp") => openklip_core::mcp_server::serve(),
        Some("layanan") => openklip_core::remote::service(),
        Some("cocokkan") => compare(PathBuf::from(arg(1)?)),
        _ => bail!(HELP),
    }
}

fn job(name: &str, args: serde_json::Value) -> Result<()> {
    let e = Engine::start()?;
    e.wait_idle();
    e.call(name, &args)?;
    e.wait_idle();
    let s = e.snapshot()?;
    for n in s["notices"].as_array().into_iter().flatten() {
        println!("{}", n["text"].as_str().unwrap_or(""));
    }
    if name == "run.now" {
        // Tunggu unggahan yang sudah diantrekan sebelum proses ini ditutup.
        for _ in 0..600 {
            let s = e.snapshot()?;
            let busy = |c: &serde_json::Value| {
                c["publications"].as_array().is_some_and(|l| l.iter().any(|p| matches!(p["status"].as_str(), Some("queued" | "submitting")) && p["last_error"].is_null()))
            };
            if !s["clips"].as_array().is_some_and(|l| l.iter().any(busy)) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        println!("{}: {}", s["runs"][0]["label"].as_str().unwrap_or(""), s["runs"][0]["reason"].as_str().unwrap_or(""));
    }
    Ok(())
}

fn compare(path: PathBuf) -> Result<()> {
    let discovery = Discovery::load_fixture(&path)?;
    let Discovery::Fixture(f) = &discovery else { bail!("data uji tidak valid") };
    let expected = f.expected_order.clone();
    let settings = Db::open(&paths::db_path())?.load_settings()?;
    let db = Db::open_in_memory()?;
    for e in &f.entries {
        db.upsert_source(&e.entry)?;
        if f.used_source_ids.contains(&e.entry.id) {
            db.record_usage(&e.entry, "import")?;
        }
    }
    for (c, t) in &f.channel_turns {
        db.mark_channel_turn(c)?;
        db.conn.execute("UPDATE channels SET last_turn_at=?2 WHERE id=?1", (c, t))?;
    }
    let ctx = pipeline::Ctx { db: Arc::new(Mutex::new(db)), settings, discovery, shared: Default::default() };
    let (recent, archive, _) = pipeline::candidates(&ctx)?;
    let got: Vec<String> = recent.iter().chain(&archive).map(|c| c.entry.id.clone()).collect();
    for (i, id) in got.iter().take(expected.len().max(20)).enumerate() {
        let mark = expected.get(i).map(|e| if e == id { "sama" } else { "BEDA" }).unwrap_or("");
        println!("{:>3}. {id} {mark}", i + 1);
    }
    if !expected.is_empty() && !got.starts_with(&expected) {
        bail!("urutan tidak sama dengan EtaKlip");
    }
    Ok(())
}
