//! Aplikasi AI di komputer ini: mencarinya, dan mendaftarkan OpenKlip sebagai server MCP di pengaturannya.

use crate::config::Settings;
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_default()
}

fn exe_names(name: &str) -> Vec<String> {
    if cfg!(windows) { ["exe", "cmd", "bat"].iter().map(|e| format!("{name}.{e}")).collect() } else { vec![name.into()] }
}

/// Program di PATH atau di folder pemasangannya yang lazim.
fn program(name: &str, extra: &[PathBuf]) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.components().count() > 1 {
        return p.is_file().then(|| p.to_path_buf());
    }
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).chain(extra.iter().cloned())
        .find_map(|d| exe_names(name).into_iter().map(|n| d.join(n)).find(|f| f.is_file()))
}

/// Paket Microsoft Store yang terpasang untuk pengguna ini, dari folder datanya.
fn store_package(prefix: &str) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    std::fs::read_dir(dirs::data_local_dir()?.join("Packages")).ok()?.flatten().map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(prefix)))
}

/// Folder program ChatGPT desktop. Resminya /usr/lib/chatgpt di Linux; kemasan lain ditemukan dari peluncurnya.
fn chatgpt_dir() -> Option<PathBuf> {
    let mut l: Vec<PathBuf> = ["/usr/lib/chatgpt", "/usr/lib64/chatgpt", "/opt/chatgpt", "/opt/ChatGPT", "/opt/chatgpt-desktop", "/opt/codex-desktop"].iter().map(PathBuf::from).collect();
    for name in ["chatgpt", "chatgpt-desktop", "codex-desktop"] {
        if let Some(d) = program(name, &[]).and_then(|p| p.canonicalize().ok()).and_then(|p| p.parent().map(Path::to_path_buf)) {
            l.push(d);
        }
    }
    l.into_iter().find(|d| d.join("resources/app.asar").is_file() || d.join("ChatGPT").is_file())
}

fn chatgpt_found() -> bool {
    if cfg!(windows) {
        return store_package("OpenAI.Codex_").is_some() || dirs::data_local_dir().is_some_and(|d| d.join("Programs/ChatGPT/ChatGPT.exe").is_file());
    }
    chatgpt_dir().is_some() || launcher(&["chatgpt", "codex-desktop"])
}

/// Ada peluncur aplikasi (.desktop) dengan nama itu.
fn launcher(names: &[&str]) -> bool {
    let mut dirs_: Vec<PathBuf> = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into()).split(':').map(PathBuf::from).collect();
    dirs_.extend(dirs::data_dir());
    dirs_.push("/var/lib/flatpak/exports/share".into());
    dirs_.iter().any(|d| names.iter().any(|n| d.join(format!("applications/{n}.desktop")).is_file()))
}

/// Program Codex: yang dipasang pengguna, atau yang dibawa ChatGPT desktop.
pub fn codex(s: &Settings) -> String {
    let set = s.codex_path.trim();
    let local = dirs::data_local_dir().unwrap_or_default();
    let name = if set.is_empty() { "codex" } else { set };
    if let Some(p) = program(name, &[home().join(".local/bin"), local.join("Programs/OpenAI/Codex/bin")]) {
        return p.to_string_lossy().into_owned();
    }
    if name == "codex" {
        if let Some(p) = chatgpt_dir().map(|d| d.join("resources/codex")).filter(|p| p.is_file()) {
            return p.to_string_lossy().into_owned();
        }
        // ChatGPT di Windows menaruh salinan Codex yang bisa dijalankan di sini, kadang di dalam folder versinya.
        if cfg!(windows) {
            let d = local.join("OpenAI/Codex/bin");
            let sub = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path());
            if let Some(p) = std::iter::once(d.clone()).chain(sub).map(|x| x.join("codex.exe")).find(|p| p.is_file()) {
                return p.to_string_lossy().into_owned();
            }
        }
    }
    name.into()
}

/// Folder data Claude desktop.
fn claude_data() -> PathBuf {
    // Aplikasi dari Microsoft Store menyimpan datanya di foldernya sendiri.
    let store = store_package("Claude_").map(|p| p.join("LocalCache/Roaming/Claude")).filter(|p| p.is_dir());
    store.unwrap_or_else(|| dirs::config_dir().unwrap_or_default().join("Claude"))
}

/// Claude Code yang dibawa Claude desktop, versi terbaru: `claude-code/<versi>/[<kode>/]claude`.
fn bundled_claude(data: &Path) -> Option<PathBuf> {
    let sub = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let exe = if cfg!(windows) { "claude.exe" } else { "claude" };
    sub(&data.join("claude-code")).into_iter().flat_map(|v| [vec![v.clone()], sub(&v)].concat()).map(|d| d.join(exe)).filter(|p| p.is_file())
        .max_by_key(|p| p.metadata().and_then(|m| m.modified()).ok())
}

/// Program Claude: yang dipasang pengguna, atau yang dibawa Claude desktop.
pub fn claude(s: &Settings) -> String {
    let name = if s.claude_path.trim().is_empty() { "claude" } else { s.claude_path.trim() };
    program(name, &[home().join(".local/bin"), home().join(".claude/local")]).or_else(|| bundled_claude(&claude_data()).filter(|_| name == "claude"))
        .map_or(name.into(), |p| p.to_string_lossy().into_owned())
}

/// Nama untuk ditampilkan, sesuai aplikasi yang memang ada di komputer ini.
pub fn label(s: &Settings, kind: &str) -> &'static str {
    match (kind, found(s, "claude"), found(s, "claude_desktop"), found(s, "chatgpt")) {
        ("claude", true, true, _) => "Claude desktop dan Claude Code",
        ("claude", false, true, _) => "Claude desktop",
        ("claude", ..) => "Claude Code",
        ("codex", .., true) => "ChatGPT desktop",
        ("codex", ..) => "Codex",
        _ => "Antigravity",
    }
}

/// Folder pengaturan yang dipakai bersama oleh ChatGPT desktop, Codex CLI, dan ekstensi editornya.
fn codex_home() -> PathBuf {
    std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(".codex"))
}

struct App {
    id: &'static str,
    name: &'static str,
    /// Cara mendapatkannya.
    link: &'static str,
    /// Membuka percakapan baru dengan teks siap kirim, kalau aplikasinya mendukung.
    chat: &'static str,
}

const TRY: &str = "Pakai%20OpenKlip%3A%20cek%20statusnya%2C%20lalu%20jelaskan%20singkat%20apa%20saja%20yang%20bisa%20kamu%20bantu.";

const APPS: &[App] = &[
    App { id: "chatgpt", name: "ChatGPT desktop", link: "https://chatgpt.com/download", chat: "codex://new?prompt=" },
    App { id: "codex", name: "Codex CLI", link: "https://learn.chatgpt.com/docs/codex-cli", chat: "" },
    App { id: "claude", name: "Claude Code", link: "https://claude.com/claude-code", chat: "" },
    App { id: "claude_desktop", name: "Claude desktop", link: "https://claude.com/download", chat: "" },
    App { id: "antigravity", name: "Antigravity", link: "https://antigravity.google/download", chat: "" },
    App { id: "cursor", name: "Cursor", link: "https://cursor.com/download", chat: "" },
    App { id: "gemini", name: "Gemini CLI", link: "https://github.com/google-gemini/gemini-cli", chat: "" },
];

fn config(id: &str) -> PathBuf {
    let h = home();
    match id {
        "chatgpt" | "codex" => codex_home().join("config.toml"),
        "claude" => h.join(".claude.json"),
        "claude_desktop" => claude_data().join("claude_desktop_config.json"),
        // Dipakai bersama oleh aplikasi, IDE, dan CLI Antigravity.
        "antigravity" => h.join(".gemini/config/mcp_config.json"),
        "cursor" => h.join(".cursor/mcp.json"),
        _ => h.join(".gemini/settings.json"),
    }
}

fn found(s: &Settings, id: &str) -> bool {
    let h = home();
    let local = dirs::data_local_dir().unwrap_or_default();
    let bins = [h.join(".local/bin"), h.join(".claude/local"), local.join("Programs/Antigravity"), local.join("Programs/Antigravity/bin"), local.join("Programs/cursor"), local.join("AnthropicClaude")];
    let has = |n: &str| program(n, &bins).is_some();
    match id {
        "chatgpt" => chatgpt_found(),
        // Codex bawaan ChatGPT sudah terwakili oleh barisnya sendiri.
        "codex" => program(if s.codex_path.trim().is_empty() { "codex" } else { s.codex_path.trim() }, &[h.join(".local/bin"), local.join("Programs/OpenAI/Codex/bin")]).is_some(),
        "claude" => has(&s.claude_path),
        "claude_desktop" => has("claude-desktop") || launcher(&["com.anthropic.Claude", "claude-desktop"]) || cfg!(windows) && (has("claude") && local.join("AnthropicClaude").is_dir() || store_package("Claude_").is_some()),
        "antigravity" => has("antigravity") || has(&s.antigravity_path) || h.join(".gemini/antigravity").is_dir(),
        "cursor" => has("cursor") || launcher(&["cursor"]) || local.join("Programs/cursor/Cursor.exe").is_file(),
        _ => has("gemini"),
    }
}

/// Server MCP yang terdaftar di pengaturan Codex dan sedang menyala.
pub(crate) fn codex_servers() -> Vec<String> {
    let Some(d) = std::fs::read_to_string(config("codex")).ok().and_then(|t| t.parse::<toml_edit::DocumentMut>().ok()) else { return vec![] };
    let l = d.get("mcp_servers").and_then(|t| t.as_table_like()).map(|t| t.iter().map(|x| x.0.to_string()).collect::<Vec<_>>()).unwrap_or_default();
    l.into_iter().filter(|n| n != "klip" && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).collect()
}

/// Program yang terdaftar sebagai `openklip` di pengaturan aplikasi itu.
fn registered(id: &str) -> Option<String> {
    let t = std::fs::read_to_string(config(id)).ok()?;
    if id == "chatgpt" || id == "codex" {
        let d: toml_edit::DocumentMut = t.parse().ok()?;
        let e = d.get("mcp_servers")?.get("openklip")?;
        if e.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            return None;
        }
        return Some(e.get("command")?.as_str()?.into());
    }
    let v: Value = serde_json::from_str(&t).ok()?;
    v["mcpServers"]["openklip"]["command"].as_str().map(String::from)
}

pub fn list(s: &Settings, exe: &str) -> Value {
    APPS.iter().map(|a| {
        let at = registered(a.id);
        let found = found(s, a.id);
        json!({"id":a.id,"name":a.name,"link":a.link,"found":found,
            "connected":at.is_some(),
            // Alamat program berubah setelah OpenKlip dipindah atau dipasang ulang.
            "stale":at.is_some_and(|p| !exe.is_empty() && p != exe),
            "chat":if a.chat.is_empty() { String::new() } else { format!("{}{TRY}", a.chat) }})
    }).collect()
}

/// Simpan lewat berkas sementara, mengikuti tautan supaya dotfiles pengguna tidak terputus.
fn save(file: &Path, text: &str) -> Result<()> {
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    std::fs::create_dir_all(file.parent().context("folder pengaturan")?)?;
    let tmp = file.with_extension("openklip-tmp");
    std::fs::write(&tmp, text)?;
    if let Ok(m) = std::fs::metadata(&file) {
        std::fs::set_permissions(&tmp, m.permissions())?;
    }
    std::fs::rename(&tmp, &file)?;
    Ok(())
}

fn read(file: &Path, name: &str) -> Result<String> {
    match std::fs::read_to_string(file) {
        Ok(t) => Ok(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(e).with_context(|| format!("pengaturan MCP {name} tidak bisa dibaca")),
    }
}

/// Tambahkan OpenKlip ke berkas MCP berbentuk JSON tanpa menyentuh server lain.
fn write_json(file: &Path, exe: &str, name: &str) -> Result<()> {
    let old = read(file, name)?;
    let mut v: Value = if old.trim().is_empty() { json!({}) } else { serde_json::from_str(&old).with_context(|| format!("pengaturan MCP {name} sedang rusak, jadi tidak diubah"))? };
    let odd = || format!("pengaturan MCP {name} bentuknya tidak dikenal, jadi tidak diubah");
    v.as_object_mut().with_context(odd)?.entry("mcpServers").or_insert_with(|| json!({})).as_object_mut().with_context(odd)?
        .insert("openklip".into(), json!({"command":exe,"args":["mcp"]}));
    save(file, &serde_json::to_string_pretty(&v)?)
}

/// Sama untuk config.toml milik ChatGPT dan Codex; komentar dan susunan pengguna tetap utuh.
fn write_toml(file: &Path, exe: &str) -> Result<()> {
    let old = read(file, "ChatGPT")?;
    let mut d: toml_edit::DocumentMut = old.parse().context("pengaturan ChatGPT (config.toml) sedang rusak, jadi tidak diubah")?;
    let odd = "pengaturan ChatGPT bentuknya tidak dikenal, jadi tidak diubah";
    let all = d.entry("mcp_servers").or_insert_with(|| {
        let mut t = toml_edit::Table::new();
        t.set_implicit(true);
        t.into()
    }).as_table_like_mut().context(odd)?;
    if all.get("openklip").is_none() {
        all.insert("openklip", toml_edit::table());
    }
    let e = all.get_mut("openklip").and_then(|x| x.as_table_like_mut()).context(odd)?;
    e.insert("command", toml_edit::value(exe));
    e.insert("args", toml_edit::value(toml_edit::Array::from_iter(["mcp"])));
    // Sambungan yang pernah dimatikan dinyalakan lagi, karena pengguna baru saja memintanya.
    e.remove("enabled");
    save(file, &d.to_string())
}

/// Jalankan servernya sekali seperti yang akan dilakukan aplikasi AI, supaya "Tersambung" benar-benar berarti jalan.
pub(crate) async fn probe(exe: &str) -> Result<()> {
    let ask = json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26","capabilities":{},"clientInfo":{"name":"openklip","version":"1"}}});
    let mut c = crate::proc::cmd(exe);
    c.arg("mcp");
    let o = crate::proc::run_with_input(c, &format!("{ask}\n"), Duration::from_secs(20), "Server MCP OpenKlip").await?;
    ensure!(String::from_utf8_lossy(&o.stdout).contains("\"protocolVersion\""), "server MCP OpenKlip tidak menjawab");
    Ok(())
}

pub async fn connect(s: &Settings, id: &str, exe: &str) -> Result<String> {
    let a = APPS.iter().find(|a| a.id == id).context("aplikasi AI ini tidak dikenal")?;
    probe(exe).await?;
    match id {
        "chatgpt" | "codex" => write_toml(&config(id), exe)?,
        "claude" => {
            // Berkasnya terus ditulis Claude Code sendiri, jadi lewat perintah resminya. Yang lama dilepas dulu supaya alamatnya ikut diperbarui.
            let p = &claude(s);
            let mut c = crate::proc::cmd(p);
            c.args(["mcp", "remove", "--scope", "user", "openklip"]);
            let _ = crate::proc::run(c, Duration::from_secs(30), a.name).await;
            let mut c = crate::proc::cmd(p);
            c.args(["mcp", "add", "--scope", "user", "openklip", "--", exe, "mcp"]);
            crate::proc::run(c, Duration::from_secs(30), a.name).await.context("Claude Code belum terpasang atau menolak")?;
        }
        _ => write_json(&config(id), exe, a.name)?,
    }
    if registered(id).as_deref() != Some(exe) {
        bail!("{} belum menyimpan sambungannya. Coba sekali lagi", a.name);
    }
    Ok(match id {
        "claude" | "codex" | "gemini" => format!("Tersambung ke {}. Buka percakapan baru, lalu minta misalnya: buatkan satu klip dengan OpenKlip.", a.name),
        _ => format!("Tersambung ke {0}. Tutup {0} sampai benar-benar keluar, buka lagi, lalu minta misalnya: buatkan satu klip dengan OpenKlip.", a.name),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claude_inside_claude_desktop_is_found() {
        let d = tempfile::tempdir().unwrap();
        assert!(bundled_claude(d.path()).is_none());
        let exe = if cfg!(windows) { "claude.exe" } else { "claude" };
        for v in ["2.1.0", "2.2.0/ab12"] {
            let f = d.path().join("claude-code").join(v);
            std::fs::create_dir_all(&f).unwrap();
            std::fs::write(f.join(exe), "x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(30));
            assert_eq!(bundled_claude(d.path()).unwrap(), f.join(exe));
        }
    }

    #[test]
    fn json_config_keeps_other_servers() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("a/mcp.json");
        write_json(&f, "/x/openklip", "Uji").unwrap();
        std::fs::write(&f, r#"{"lain":1,"mcpServers":{"a":{"command":"a"},"openklip":{"command":"lama"}}}"#).unwrap();
        write_json(&f, "/x/openklip", "Uji").unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!((v["lain"].as_i64(), v["mcpServers"]["a"]["command"].as_str(), v["mcpServers"]["openklip"]["command"].as_str()), (Some(1), Some("a"), Some("/x/openklip")));
        for bad in ["{rusak", "[]", r#"{"mcpServers":3}"#] {
            std::fs::write(&f, bad).unwrap();
            assert!(write_json(&f, "/x", "Uji").is_err());
            assert_eq!(std::fs::read_to_string(&f).unwrap(), bad);
        }
    }

    #[test]
    fn toml_config_keeps_comments_and_settings() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("config.toml");
        write_toml(&f, r"C:\Program Files\OpenKlip\openklip-cli.exe").unwrap();
        let t = std::fs::read_to_string(&f).unwrap();
        assert!(t.starts_with("[mcp_servers.openklip]"), "{t}");
        let old = "# punyaku\nmodel = \"x\"\n\n[mcp_servers.lain]\ncommand = \"npx\" # jangan dihapus\n\n[mcp_servers.openklip]\ncommand = \"lama\"\nenabled = false\nstartup_timeout_sec = 9\n\n[fitur]\na = true\n";
        std::fs::write(&f, old).unwrap();
        write_toml(&f, "/x/openklip").unwrap();
        let t = std::fs::read_to_string(&f).unwrap();
        for part in ["# punyaku\nmodel = \"x\"", "command = \"npx\" # jangan dihapus", "command = \"/x/openklip\"", "startup_timeout_sec = 9", "[fitur]\na = true"] {
            assert!(t.contains(part), "{part}\n{t}");
        }
        assert!(!t.contains("lama") && !t.contains("enabled"));
        std::fs::write(&f, "[rusak").unwrap();
        assert!(write_toml(&f, "/x").is_err());
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[rusak");
    }

    #[test]
    fn list_has_every_app_once() {
        let v = list(&Settings::default(), "/x/openklip");
        let l = v.as_array().unwrap();
        assert_eq!(l.len(), APPS.len());
        assert!(l[0]["chat"].as_str().unwrap().starts_with("codex://new?prompt=") && !l[0]["chat"].as_str().unwrap().contains(' '));
    }
}
