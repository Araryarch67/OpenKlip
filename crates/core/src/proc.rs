//! Proses anak (FFmpeg, yt-dlp, VoxCPM2, perencana, renderer EtaKlip) dengan batas waktu.

use anyhow::{Result, anyhow, bail};
use std::collections::BTreeMap;
use std::process::Output;
use std::sync::Mutex;
use std::time::Duration;
use tokio::process::Command;

pub fn cmd(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: jangan munculkan jendela konsol untuk proses anak.
        c.creation_flags(0x0800_0000);
    }
    c.kill_on_drop(true);
    c.stdin(std::process::Stdio::null());
    c
}

/// Mematikan proses beserta semua anaknya bila tidak ditunggu sampai selesai (dihentikan pengguna atau
/// lewat batas waktu). `kill_on_drop` hanya mematikan induknya, padahal yt-dlp menjalankan FFmpeg sendiri.
struct Tree(Option<u32>);

impl Drop for Tree {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            kill_tree(pid);
        }
    }
}

#[cfg(windows)]
fn kill_tree(pid: u32) {
    let _ = cmd("taskkill").as_std_mut().args(["/T", "/F", "/PID", &pid.to_string()]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

#[cfg(target_os = "linux")]
fn kill_tree(pid: u32) {
    // Diulang karena proses yang masih hidup bisa membuat anak baru di antara pembacaan dan pematian.
    let mut seen = vec![];
    for _ in 0..3 {
        let new: Vec<u32> = family(pid).into_iter().filter(|p| !seen.contains(p)).collect();
        if new.is_empty() {
            break;
        }
        for p in &new {
            if let Ok(p) = i32::try_from(*p) {
                // SAFETY: kill hanya menerima angka. Induknya belum ditunggu, jadi nomornya belum dipakai proses lain.
                unsafe { libc::kill(p, libc::SIGSTOP) };
            }
        }
        seen.extend(new);
    }
    for p in seen {
        if let Ok(p) = i32::try_from(p) {
            // SAFETY: sama seperti di atas; proses yang sedang dibekukan tidak bisa selesai lalu digantikan.
            unsafe { libc::kill(p, libc::SIGKILL) };
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
fn kill_tree(_: u32) {}

/// Proses ini dan semua keturunannya, induk lebih dulu.
#[cfg(target_os = "linux")]
fn family(root: u32) -> Vec<u32> {
    let mut all = vec![];
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        // Nama program di dalam kurung boleh berisi spasi dan kurung, jadi dibaca dari kurung terakhir.
        let Ok(stat) = std::fs::read_to_string(e.path().join("stat")) else { continue };
        let Some(parent) = stat.rsplit_once(')').and_then(|x| x.1.split_whitespace().nth(1)?.parse::<u32>().ok()) else { continue };
        all.push((pid, parent));
    }
    let mut l = vec![root];
    let mut i = 0;
    while i < l.len() {
        let up = l[i];
        l.extend(all.iter().filter(|x| x.1 == up).map(|x| x.0));
        i += 1;
    }
    l
}

/// Tunggu proses selesai dan ambil keluarannya. Bila tidak jadi ditunggu, seluruh keluarganya dimatikan.
async fn finish(child: tokio::process::Child, timeout: Duration, what: &str) -> Result<Output> {
    let pid = child.id();
    let out = child.wait_with_output();
    tokio::pin!(out);
    // Dibuat setelah `out` supaya dilepas lebih dulu: anak-anaknya hanya bisa dicari selama induknya masih ada.
    let mut tree = Tree(pid);
    let r = tokio::time::timeout(timeout, out.as_mut()).await;
    if r.is_ok() {
        tree.0 = None;
    }
    r.map_err(|_| anyhow!("{what}: melewati batas waktu {}s", timeout.as_secs()))?.map_err(|e| anyhow!("{what}: gagal dijalankan ({e})"))
}

/// Versi utama FFmpeg ini; `None` bila tidak terbaca atau bangunan harian, yang dianggap terbaru.
pub async fn ffmpeg_major(ffmpeg: &str) -> Option<u32> {
    static KNOWN: Mutex<BTreeMap<String, Option<u32>>> = Mutex::new(BTreeMap::new());
    let seen = KNOWN.lock().unwrap().get(ffmpeg).copied();
    if let Some(x) = seen {
        return x;
    }
    let mut c = cmd(ffmpeg);
    c.arg("-version");
    let o = run(c, Duration::from_secs(20), "ffmpeg").await.ok()?;
    let x = major(&String::from_utf8_lossy(&o.stdout));
    KNOWN.lock().unwrap().insert(ffmpeg.into(), x);
    x
}

/// Opsi untuk membaca filter dari berkas. Namanya berganti di FFmpeg 7, dan banyak Linux masih memakai versi sebelumnya.
pub async fn filter_file(ffmpeg: &str) -> &'static str {
    if ffmpeg_major(ffmpeg).await.is_some_and(|m| m < 7) { "-filter_complex_script" } else { "-/filter_complex" }
}

/// Versi utama dari "ffmpeg version 6.1.1-3ubuntu5 …"; bangunan harian ("N-117…") dianggap terbaru.
fn major(out: &str) -> Option<u32> {
    let v = out.split_whitespace().nth(2)?.trim_start_matches('n');
    v.split('.').next()?.parse().ok()
}

pub async fn run(mut c: Command, timeout: Duration, what: &str) -> Result<Output> {
    c.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let child = c.spawn().map_err(|e| anyhow!("{what}: gagal dijalankan ({e})"))?;
    let out = finish(child, timeout, what).await?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: String = err.lines().rev().take(8).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
        bail!("{what}: keluar dengan {} — {}", out.status, tidy(&tail));
    }
    Ok(out)
}

/// Tautan panjang disembunyikan: tidak terbaca orang, dan tautan unduhan YouTube memuat alamat IP pengguna.
fn tidy(s: &str) -> String {
    s.lines().map(|l| l.split(' ').map(|w| if w.contains("://") && w.len() > 90 { "(tautan)" } else { w }).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

/// Seperti `run`, dengan teks dikirim lewat stdin.
pub async fn run_with_input(mut c: Command, input: &str, timeout: Duration, what: &str) -> Result<Output> {
    use std::process::Stdio;
    use tokio::io::AsyncWriteExt;
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| anyhow!("{what}: gagal dijalankan ({e})"))?;
    if let Some(mut i) = child.stdin.take() {
        i.write_all(input.as_bytes()).await.ok();
    }
    let out = finish(child, timeout, what).await?;
    if !out.status.success() {
        let raw = if out.stderr.is_empty() { &out.stdout } else { &out.stderr };
        let t = String::from_utf8_lossy(raw);
        let tail: String = t.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
        bail!("{what}: keluar dengan {} — {}", out.status, tidy(&tail));
    }
    Ok(out)
}

/// Pecah template perintah seperti shell sederhana (mendukung kutip "..." dan '...'),
/// lalu ganti placeholder `{nama}` per argumen sehingga nilai berspasi tetap satu argumen.
pub fn expand_template(template: &str, vars: &[(&str, &str)]) -> Result<Vec<String>> {
    let mut args = vec![];
    let mut cur = String::new();
    let mut in_arg = false;
    let mut quote: Option<char> = None;
    for ch in template.chars() {
        match (quote, ch) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => {
                quote = Some(ch);
                in_arg = true;
            }
            (None, c) if c.is_whitespace() => {
                if in_arg {
                    args.push(std::mem::take(&mut cur));
                    in_arg = false;
                }
            }
            (None, c) => {
                cur.push(c);
                in_arg = true;
            }
        }
    }
    if quote.is_some() {
        bail!("template perintah memiliki kutip yang tidak ditutup");
    }
    if in_arg {
        args.push(cur);
    }
    if args.is_empty() {
        bail!("template perintah kosong");
    }
    Ok(args
        .into_iter()
        .map(|a| {
            let mut a = a;
            for (k, v) in vars {
                a = a.replace(&format!("{{{k}}}"), v);
            }
            a
        })
        .collect())
}

pub fn template_command(template: &str, vars: &[(&str, &str)]) -> Result<Command> {
    let args = expand_template(template, vars)?;
    let mut c = cmd(&args[0]);
    c.args(&args[1..]);
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_ffmpeg_versions() {
        let v = |x: &str| major(&format!("ffmpeg version {x} Copyright (c)"));
        assert_eq!([v("4.4.2-0ubuntu0.22.04.1"), v("6.1.1-3ubuntu5"), v("n9.1"), v("7.1-full_build-www.gyan.dev"), v("N-117-gabc")], [Some(4), Some(6), Some(9), Some(7), None]);
    }

    #[test]
    fn errors_hide_long_links() {
        let l = format!("Error opening https://x.googlevideo.com/videoplayback?ip=1.2.3.4&{}\nHTTP 403", "a".repeat(90));
        assert_eq!(tidy(&l), "Error opening (tautan)\nHTTP 403");
        assert_eq!(tidy("lihat https://github.com/yt-dlp"), "lihat https://github.com/yt-dlp");
    }

    /// Anak yang masih hidup setelah dihentikan tetap membebani komputer.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn stopping_kills_grandchildren() {
        let alive = |f: &std::path::Path| {
            let pid = std::fs::read_to_string(f).unwrap();
            let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).unwrap_or_default();
            stat.rsplit_once(')').is_some_and(|x| !x.1.trim_start().starts_with('Z'))
        };
        for by_timeout in [false, true] {
            let f = std::env::temp_dir().join(format!("openklip-cucu-{}-{by_timeout}", std::process::id()));
            let _ = std::fs::remove_file(&f);
            let mut c = cmd("sh");
            c.arg("-c").arg(format!("sh -c 'sleep 60 & echo $! > \"{}\"; wait'; true", f.display()));
            let wait = Duration::from_millis(if by_timeout { 1500 } else { 60_000 });
            let t = tokio::spawn(run(c, wait, "uji"));
            for _ in 0..100 {
                if std::fs::read_to_string(&f).is_ok_and(|x| x.ends_with('\n')) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert!(alive(&f));
            if !by_timeout {
                t.abort();
            }
            assert_eq!(t.await.is_err(), !by_timeout);
            for _ in 0..100 {
                if !alive(&f) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            assert!(!alive(&f), "cucunya masih hidup");
            let _ = std::fs::remove_file(&f);
        }
    }

    #[test]
    fn template_split() {
        let a = expand_template(r#"python "C:\Vox CPM\run.py" --text-file {text_file} --out={output}"#, &[
            ("text_file", "C:\\a b\\t.txt"),
            ("output", "o.wav"),
        ])
        .unwrap();
        assert_eq!(a, vec!["python", "C:\\Vox CPM\\run.py", "--text-file", "C:\\a b\\t.txt", "--out=o.wav"]);
    }
}
