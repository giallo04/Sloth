// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-19: protocollo MCP end-to-end sul binario `sloth-mcp` (senza toccare `sloth`).

use std::io::{Read, Write};
use std::process::{Command, Stdio};

fn session(input: &str) -> Vec<serde_json::Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_sloth-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("avvio sloth-mcp");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let mut out = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut out)
        .unwrap();
    let _ = child.wait();
    out.lines()
        .map(|l| serde_json::from_str(l).expect("riga JSON"))
        .collect()
}

#[test]
fn initialize_e_lista_tool() {
    let r = session(concat!(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"resources/list\"}\n",
    ));
    assert_eq!(r.len(), 3, "la notifica non produce risposta");
    assert_eq!(r[0]["result"]["serverInfo"]["name"], "sloth-mcp");
    assert_eq!(r[1]["result"]["tools"].as_array().unwrap().len(), 10);
    assert_eq!(r[2]["result"]["resources"].as_array().unwrap().len(), 2);
}

#[test]
fn json_malformato_da_errore_di_parse() {
    let r = session("non json\n");
    assert_eq!(r[0]["error"]["code"], -32700);
}

#[test]
fn tool_sconosciuto_e_is_error() {
    let r = session(
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"zzz\",\"arguments\":{}}}\n",
    );
    assert_eq!(r[0]["result"]["isError"], true);
}
