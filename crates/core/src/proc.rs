//! Proses anak (FFmpeg, yt-dlp, VoxCPM2, perencana, renderer EtaKlip) dengan batas waktu.

use anyhow::{Result, anyhow, bail};
use std::process::Output;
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

pub async fn run(mut c: Command, timeout: Duration, what: &str) -> Result<Output> {
    let out = tokio::time::timeout(timeout, c.output())
        .await
        .map_err(|_| anyhow!("{what}: melewati batas waktu {}s", timeout.as_secs()))?
        .map_err(|e| anyhow!("{what}: gagal dijalankan ({e})"))?;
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
    let out = tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .map_err(|_| anyhow!("{what}: melewati batas waktu {}s", timeout.as_secs()))??;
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
    fn errors_hide_long_links() {
        let l = format!("Error opening https://x.googlevideo.com/videoplayback?ip=1.2.3.4&{}\nHTTP 403", "a".repeat(90));
        assert_eq!(tidy(&l), "Error opening (tautan)\nHTTP 403");
        assert_eq!(tidy("lihat https://github.com/yt-dlp"), "lihat https://github.com/yt-dlp");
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
