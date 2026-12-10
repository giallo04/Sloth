// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Avanzamento animato e watchdog per `sloth build`.
//!
//! Il build gira in un processo figlio (stesso eseguibile, `SLOTH_UI_CHILD=1`) con stdout e
//! stderr in pipe. Il padre inoltra l'output e disegna una barra ASCII sulla riga corrente,
//! cancellandola prima di ogni riga inoltrata. Il kernel annuncia le fasi con righe `\x01P:testo`.
//! `--timeout SEC` (o `SLOTH_TIMEOUT`) termina il figlio allo scadere; `--no-ui` o
//! `SLOTH_NO_UI=1` disattivano l'animazione.

use std::io::{BufRead, BufReader, IsTerminal, Read, Write};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const MAX_COLS: usize = 78;

struct Ui {
    enabled: bool,
    phase: String,
    phase_at: Instant,
    drawn: usize,
    mid_line: bool,
}

fn lock(ui: &Mutex<Ui>) -> MutexGuard<'_, Ui> {
    ui.lock().unwrap_or_else(|e| e.into_inner())
}

fn erase(ui: &mut Ui) {
    if ui.drawn > 0 {
        let mut e = std::io::stderr();
        let _ = write!(e, "\r{}\r", " ".repeat(ui.drawn));
        let _ = e.flush();
        ui.drawn = 0;
    }
}

fn draw(ui: &mut Ui, start: Instant, tick: usize) {
    if !ui.enabled || ui.mid_line {
        return;
    }
    const W: usize = 16;
    const SEG: usize = 4;
    let period = 2 * (W - SEG);
    let mut pos = tick % period;
    if pos > W - SEG {
        pos = period - pos;
    }
    let bar = format!(
        "{}{}{}",
        " ".repeat(pos),
        "=".repeat(SEG),
        " ".repeat(W - SEG - pos)
    );
    let secs = start.elapsed().as_secs();
    let quiet = ui.phase_at.elapsed().as_secs();
    let mut line = format!("[{bar}] {:02}:{:02}  {}", secs / 60, secs % 60, ui.phase);
    if quiet >= 8 {
        line.push_str(&format!("  (+{quiet}s senza eventi: booleane/analisi?)"));
    }
    if line.chars().count() > MAX_COLS {
        line = line.chars().take(MAX_COLS).collect();
    }
    let width = line.chars().count();
    let pad = ui.drawn.saturating_sub(width);
    let mut e = std::io::stderr();
    let _ = write!(e, "\r{line}{}", " ".repeat(pad));
    let _ = e.flush();
    ui.drawn = width + pad;
}

fn forward(ui: &Mutex<Ui>, chunk: &[u8], to_stderr: bool) {
    let mut g = lock(ui);
    erase(&mut g);
    let text = String::from_utf8_lossy(chunk);
    if to_stderr {
        let mut o = std::io::stderr().lock();
        let _ = o.write_all(text.as_bytes());
        let _ = o.flush();
    } else {
        let mut o = std::io::stdout().lock();
        let _ = o.write_all(text.as_bytes());
        let _ = o.flush();
    }
    g.mid_line = !chunk.ends_with(b"\n");
}

fn pump<R: Read>(r: R, ui: Arc<Mutex<Ui>>, to_stderr: bool) {
    let mut rd = BufReader::new(r);
    let mut buf: Vec<u8> = Vec::new();
    loop {
        buf.clear();
        match rd.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {}
        }
        if to_stderr && buf.starts_with(b"\x01P:") {
            let t = String::from_utf8_lossy(&buf[3..]).trim().to_string();
            let mut g = lock(&ui);
            g.phase = t;
            g.phase_at = Instant::now();
            continue;
        }
        forward(&ui, &buf, to_stderr);
    }
}

/// Se applicabile esegue `build` in un processo figlio con animazione/watchdog e ritorna il
/// codice di uscita; altrimenti `None` e il chiamante prosegue normalmente.
pub fn maybe_run() -> Option<ExitCode> {
    if std::env::var_os("SLOTH_UI_CHILD").is_some() {
        return None;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("build") {
        return None;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        return None;
    }
    let mut timeout: Option<u64> = std::env::var("SLOTH_TIMEOUT")
        .ok()
        .and_then(|v| v.parse().ok());
    let mut no_ui = std::env::var_os("SLOTH_NO_UI").is_some();
    let mut child_args: Vec<String> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--timeout" => timeout = it.next().and_then(|v| v.parse().ok()),
            "--no-ui" => no_ui = true,
            _ => child_args.push(a),
        }
    }
    let timeout = timeout.filter(|&t| t > 0);
    let ui_on = !no_ui && std::io::stderr().is_terminal();
    if !ui_on && timeout.is_none() {
        return None;
    }

    let exe = std::env::current_exe().ok()?;
    let mut child = Command::new(exe)
        .args(&child_args)
        .env("SLOTH_UI_CHILD", "1")
        .stdin(Stdio::inherit())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let start = Instant::now();
    let ui = Arc::new(Mutex::new(Ui {
        enabled: ui_on,
        phase: "avvio e valutazione del modello".to_string(),
        phase_at: Instant::now(),
        drawn: 0,
        mid_line: false,
    }));
    let done = Arc::new(AtomicBool::new(false));

    let t_out = child.stdout.take().map(|o| {
        let ui = ui.clone();
        std::thread::spawn(move || pump(o, ui, false))
    });
    let t_err = child.stderr.take().map(|o| {
        let ui = ui.clone();
        std::thread::spawn(move || pump(o, ui, true))
    });
    let anim = {
        let ui = ui.clone();
        let done = done.clone();
        std::thread::spawn(move || {
            let mut tick = 0usize;
            while !done.load(Ordering::Relaxed) {
                {
                    let mut g = lock(&ui);
                    draw(&mut g, start, tick);
                }
                tick += 1;
                std::thread::sleep(Duration::from_millis(90));
            }
        })
    };

    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) => {}
            Err(_) => break None,
        }
        if let Some(t) = timeout {
            if start.elapsed() >= Duration::from_secs(t) {
                timed_out = true;
                let _ = child.kill();
                break child.wait().ok();
            }
        }
        std::thread::sleep(Duration::from_millis(40));
    };

    if let Some(h) = t_out {
        let _ = h.join();
    }
    if let Some(h) = t_err {
        let _ = h.join();
    }
    done.store(true, Ordering::Relaxed);
    let _ = anim.join();
    let last_phase = {
        let mut g = lock(&ui);
        erase(&mut g);
        g.phase.clone()
    };

    if timed_out {
        eprintln!(
            "sloth: tempo massimo di {} s superato; ultima fase annunciata: {}",
            timeout.unwrap_or(0),
            last_phase
        );
        return Some(ExitCode::from(124));
    }
    if ui_on {
        eprintln!(
            "sloth: build terminato in {:.1} s",
            start.elapsed().as_secs_f64()
        );
    }
    match status.and_then(|s| s.code()) {
        Some(c) if (0..=255).contains(&c) => Some(ExitCode::from(c as u8)),
        Some(c) => {
            eprintln!(
                "sloth: il processo di build e' terminato in modo anomalo (codice 0x{:08X}){}",
                c as u32,
                if c as u32 == 0xC000_00FD {
                    ": stack overflow"
                } else {
                    ""
                }
            );
            Some(ExitCode::from(101))
        }
        None => Some(ExitCode::from(101)),
    }
}
