// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Server MCP per Sloth (M-19): JSON-RPC 2.0 su stdio, un messaggio per riga.
//!
//! Tool: `check`, `build`, `estimate`, `preview`, `docs`. Ogni tool invoca il
//! binario `sloth` come sottoprocesso (`SLOTH_BIN`, oppure accanto a questo
//! eseguibile, oppure `sloth` nel PATH): nessun accoppiamento con le API interne.
//! Risorse: `sloth://llms-min.txt` e `sloth://llms-full.txt`.

use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Dopo questo numero di check/build falliti consecutivi il server chiede di
/// fermarsi e interpellare l'utente (ciclo errore -> `fixes`).
const MAX_FIX_ATTEMPTS: u32 = 3;
/// Numero massimo di PNG restituiti da `preview`.
const MAX_PREVIEW_IMAGES: usize = 4;

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Codifica base64 standard con padding.
fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn sloth_bin() -> PathBuf {
    if let Ok(p) = std::env::var("SLOTH_BIN") {
        return PathBuf::from(p);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let name = if cfg!(windows) { "sloth.exe" } else { "sloth" };
        let cand = dir.join(name);
        if cand.is_file() {
            return cand;
        }
    }
    PathBuf::from("sloth")
}

struct Run {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run_sloth(args: &[String]) -> Result<Run, String> {
    let out = Command::new(sloth_bin())
        .args(args)
        .output()
        .map_err(|e| format!("cannot run `sloth`: {e} (set SLOTH_BIN)"))?;
    Ok(Run {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

fn tool_def(name: &str, desc: &str, props: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": desc,
        "inputSchema": {"type": "object", "properties": props, "required": required}
    })
}

fn tools_list() -> Value {
    let source = json!({"type": "string", "description": "Sorgente Sloth (.sloth)"});
    let set = json!({"type": "object", "description": "Override dei param: {nome: valore}", "additionalProperties": {"type": ["string", "number"]}});
    json!([
        tool_def(
            "check",
            "Controlla il sorgente senza costruire la geometria. Restituisce i diagnostici JSON (con `fixes` quando disponibili).",
            json!({"source": source, "lang": {"type": "string", "enum": ["en", "it"]}}),
            &["source"]
        ),
        tool_def(
            "build",
            "Compila il sorgente ed esporta le parti. Restituisce il report JSON e i file prodotti.",
            json!({"source": source, "set": set, "export": {"type": "string", "description": "stl,3mf,obj,ply,glb,png"}}),
            &["source"]
        ),
        tool_def(
            "estimate",
            "Stima celle e triangoli senza costruire (build --dry-run).",
            json!({"source": source, "set": set}),
            &["source"]
        ),
        tool_def(
            "preview",
            "Anteprime PNG del modello (restituite come immagini).",
            json!({"source": source, "set": set, "view": {"type": "string", "description": "iso,front,back,left,right,top,bottom"}, "part": {"type": "string"}, "size": {"type": "integer"}}),
            &["source"]
        ),
        tool_def(
            "docs",
            "Documentazione del linguaggio per LLM: bundle `min` o `full`, oppure il riferimento di un modulo.",
            json!({"bundle": {"type": "string", "enum": ["min", "full"]}, "topic": {"type": "string"}}),
            &[]
        ),
    ])
}

fn set_args(args: &Value) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(obj) = args.get("set").and_then(Value::as_object) {
        for (k, val) in obj {
            let s = match val {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            v.push("--set".to_string());
            v.push(format!("{k}={s}"));
        }
    }
    v
}

/// Cartella di lavoro per una chiamata; nome univoco per processo e contatore.
fn work_dir(counter: u64) -> Result<PathBuf, String> {
    let d = std::env::temp_dir().join(format!("sloth-mcp-{}-{counter}", std::process::id()));
    std::fs::create_dir_all(&d).map_err(|e| format!("cannot create `{}`: {e}", d.display()))?;
    Ok(d)
}

fn write_source(dir: &Path, source: &str) -> Result<PathBuf, String> {
    let p = dir.join("model.sloth");
    std::fs::write(&p, source).map_err(|e| format!("cannot write source: {e}"))?;
    Ok(p)
}

fn text_content(s: String) -> Value {
    json!({"type": "text", "text": s})
}

fn list_files(dir: &Path, ext: Option<&str>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .filter(|p| match ext {
                    Some(x) => p.extension().and_then(|e| e.to_str()) == Some(x),
                    None => p.file_name().and_then(|n| n.to_str()) != Some("model.sloth"),
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

struct Server {
    failures: u32,
    counter: u64,
}

impl Server {
    fn new() -> Self {
        Server {
            failures: 0,
            counter: 0,
        }
    }

    /// Aggiorna il contatore dei tentativi e, se serve, aggiunge l'avviso.
    fn attempt_note(&mut self, ok: bool) -> Option<String> {
        if ok {
            self.failures = 0;
            return None;
        }
        self.failures += 1;
        if self.failures >= MAX_FIX_ATTEMPTS {
            Some(format!(
                "STOP: {} tentativi consecutivi falliti. Non riprovare alla cieca: spiega all'utente il problema e chiedi come procedere.",
                self.failures
            ))
        } else {
            Some(format!(
                "Tentativo {}/{}: applica i `fixes` dei diagnostici (se presenti) e riprova.",
                self.failures, MAX_FIX_ATTEMPTS
            ))
        }
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> Result<Value, String> {
        match name {
            "docs" => {
                let mut a = vec!["docs".to_string()];
                if let Some(b) = args.get("bundle").and_then(Value::as_str) {
                    a.push("--bundle".into());
                    a.push(b.into());
                } else if let Some(t) = args.get("topic").and_then(Value::as_str) {
                    a.push("--topic".into());
                    a.push(t.into());
                }
                let r = run_sloth(&a)?;
                let body = if r.ok { r.stdout } else { r.stderr };
                Ok(json!({"content": [text_content(body)], "isError": !r.ok}))
            }
            "check" | "build" | "estimate" | "preview" => {
                let source = args
                    .get("source")
                    .and_then(Value::as_str)
                    .ok_or("missing `source`")?;
                self.counter += 1;
                let dir = work_dir(self.counter)?;
                let file = write_source(&dir, source)?;
                let file_s = file.to_string_lossy().into_owned();
                let out_s = dir.to_string_lossy().into_owned();
                let mut a: Vec<String> = Vec::new();
                match name {
                    "check" => {
                        a.extend(["check".into(), file_s, "--format".into(), "json".into()]);
                        if let Some(l) = args.get("lang").and_then(Value::as_str) {
                            a.extend(["--lang".into(), l.into()]);
                        }
                    }
                    "build" => {
                        a.extend([
                            "build".into(),
                            file_s,
                            "--format".into(),
                            "json".into(),
                            "--out".into(),
                            out_s,
                        ]);
                        if let Some(e) = args.get("export").and_then(Value::as_str) {
                            a.extend(["--export".into(), e.into()]);
                        }
                        a.extend(set_args(args));
                    }
                    "estimate" => {
                        a.extend(["estimate".into(), file_s]);
                        a.extend(set_args(args));
                    }
                    _ => {
                        a.extend(["preview".into(), file_s, "--out".into(), out_s]);
                        for (key, flag) in [("view", "--view"), ("part", "--part")] {
                            if let Some(v) = args.get(key).and_then(Value::as_str) {
                                a.extend([flag.into(), v.into()]);
                            }
                        }
                        if let Some(n) = args.get("size").and_then(Value::as_u64) {
                            a.extend(["--size".into(), n.to_string()]);
                        }
                        a.extend(set_args(args));
                    }
                }
                let r = run_sloth(&a)?;
                let mut content = Vec::new();
                let mut body = r.stdout.clone();
                if !r.stderr.trim().is_empty() {
                    body.push_str("\n--- stderr ---\n");
                    body.push_str(&r.stderr);
                }
                content.push(text_content(body));
                if name == "build" {
                    let files: Vec<String> = list_files(&dir, None)
                        .iter()
                        .filter_map(|p| p.file_name().and_then(|n| n.to_str()).map(String::from))
                        .collect();
                    content.push(text_content(format!(
                        "Output in `{}`: {}",
                        dir.display(),
                        files.join(", ")
                    )));
                }
                if name == "preview" {
                    for p in list_files(&dir, Some("png"))
                        .into_iter()
                        .take(MAX_PREVIEW_IMAGES)
                    {
                        if let Ok(bytes) = std::fs::read(&p) {
                            content.push(
                                json!({"type": "image", "data": base64(&bytes), "mimeType": "image/png"}),
                            );
                        }
                    }
                }
                if matches!(name, "check" | "build")
                    && let Some(note) = self.attempt_note(r.ok)
                {
                    content.push(text_content(note));
                }
                Ok(json!({"content": content, "isError": !r.ok}))
            }
            other => Err(format!("unknown tool `{other}`")),
        }
    }

    fn read_resource(&self, uri: &str) -> Result<Value, String> {
        let bundle = match uri {
            "sloth://llms-min.txt" => "min",
            "sloth://llms-full.txt" => "full",
            other => return Err(format!("unknown resource `{other}`")),
        };
        let r = run_sloth(&["docs".into(), "--bundle".into(), bundle.into()])?;
        if !r.ok {
            return Err(r.stderr);
        }
        Ok(json!({"contents": [{"uri": uri, "mimeType": "text/plain", "text": r.stdout}]}))
    }

    /// Gestisce un messaggio JSON-RPC; `None` per le notifiche.
    fn handle(&mut self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let result: Result<Value, (i64, String)> = match method {
            "initialize" => Ok(json!({
                "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or("2024-11-05"),
                "capabilities": {"tools": {}, "resources": {}},
                "serverInfo": {"name": "sloth-mcp", "version": env!("CARGO_PKG_VERSION")}
            })),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools_list()})),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match self.call_tool(name, &args) {
                    Ok(v) => Ok(v),
                    Err(e) => Ok(json!({"content": [text_content(e)], "isError": true})),
                }
            }
            "resources/list" => Ok(json!({"resources": [
                {"uri": "sloth://llms-min.txt", "name": "Sloth - guida breve", "mimeType": "text/plain"},
                {"uri": "sloth://llms-full.txt", "name": "Sloth - guida completa", "mimeType": "text/plain"}
            ]})),
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                self.read_resource(uri).map_err(|e| (-32002, e))
            }
            m if m.starts_with("notifications/") => return None,
            _ => Err((-32601, format!("method not found: {method}"))),
        };
        let id = id?;
        Some(match result {
            Ok(r) => json!({"jsonrpc": "2.0", "id": id, "result": r}),
            Err((code, message)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
            }
        })
    }
}

fn main() {
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut server = Server::new();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => server.handle(&msg),
            Err(e) => Some(
                json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": format!("parse error: {e}")}}),
            ),
        };
        if let Some(r) = reply {
            let mut out = stdout.lock();
            if writeln!(out, "{r}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_vettori_rfc4648() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn tools_list_ha_i_cinque_tool() {
        let names: Vec<String> = tools_list()
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(names, ["check", "build", "estimate", "preview", "docs"]);
    }

    #[test]
    fn tentativi_si_fermano_al_terzo_fallimento() {
        let mut s = Server::new();
        assert!(s.attempt_note(false).unwrap().starts_with("Tentativo 1/3"));
        assert!(s.attempt_note(false).unwrap().starts_with("Tentativo 2/3"));
        assert!(s.attempt_note(false).unwrap().starts_with("STOP"));
        assert!(s.attempt_note(true).is_none());
        assert!(s.attempt_note(false).unwrap().starts_with("Tentativo 1/3"));
    }

    #[test]
    fn initialize_e_notifiche() {
        let mut s = Server::new();
        let r = s
            .handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}))
            .unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "sloth-mcp");
        assert!(
            s.handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
                .is_none()
        );
        let e = s
            .handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "nope"}))
            .unwrap();
        assert_eq!(e["error"]["code"], -32601);
    }

    #[test]
    fn set_args_formatta_coppie() {
        let v = set_args(&json!({"set": {"h": "10mm"}}));
        assert_eq!(v, ["--set", "h=10mm"]);
    }
}
