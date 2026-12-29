//! Klien MCP minimal lewat stdio (JSON-RPC per baris). Dipakai untuk mengendalikan FilmCraft.

use crate::proc;
use anyhow::{Context, Result, anyhow, bail};
use serde_json::{Value, json};
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout};

pub struct McpClient {
    _child: Child,
    stdin: ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    next_id: u64,
    name: &'static str,
}

impl McpClient {
    pub async fn spawn(program: &str, args: &[&str], name: &'static str) -> Result<Self> {
        let mut c = proc::cmd(program);
        c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut child = c.spawn().map_err(|e| anyhow!("{name}: gagal dijalankan ({e})"))?;
        let stdin = child.stdin.take().context("stdin MCP")?;
        let lines = BufReader::new(child.stdout.take().context("stdout MCP")?).lines();
        let mut me = McpClient { _child: child, stdin, lines, next_id: 0, name };
        me.request(
            "initialize",
            json!({"protocolVersion":"2025-06-18","capabilities":{},
                   "clientInfo":{"name":"openklip","version":env!("CARGO_PKG_VERSION")}}),
            Duration::from_secs(30),
        )
        .await?;
        me.send(&json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}})).await?;
        Ok(me)
    }

    async fn send(&mut self, v: &Value) -> Result<()> {
        let mut line = serde_json::to_vec(v)?;
        line.push(b'\n');
        self.stdin.write_all(&line).await?;
        self.stdin.flush().await?;
        Ok(())
    }

    async fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).await?;
        let name = self.name;
        let lines = &mut self.lines;
        let wait = async {
            loop {
                let Some(line) = lines.next_line().await? else { bail!("{name}: koneksi MCP terputus") };
                // Notifikasi dan baris lain yang bukan jawaban kita dilewati.
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                if v["id"].as_u64() != Some(id) {
                    continue;
                }
                if let Some(e) = v.get("error") {
                    bail!("{name}: {}", e["message"].as_str().unwrap_or("kesalahan MCP"));
                }
                return Ok(v["result"].clone());
            }
        };
        tokio::time::timeout(timeout, wait)
            .await
            .map_err(|_| anyhow!("{name}: {method} melewati batas waktu {}s", timeout.as_secs()))?
    }

    /// Panggil alat MCP; isi teks jawaban diurai sebagai JSON bila bisa.
    pub async fn call_tool(&mut self, tool: &str, arguments: Value, timeout: Duration) -> Result<Value> {
        let r = self.request("tools/call", json!({"name":tool,"arguments":arguments}), timeout).await?;
        let text = r["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if r["isError"].as_bool() == Some(true) {
            bail!("{}: {}", self.name, text);
        }
        Ok(serde_json::from_str(&text).unwrap_or(Value::String(text)))
    }
}
