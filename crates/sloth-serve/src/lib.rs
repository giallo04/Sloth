// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `sloth-serve`: a local web studio (editor, 3D preview, diagnostics) on 127.0.0.1.
//!
//! Wire it into `sloth-cli` with a `Serve(sloth_serve::ServeArgs)` subcommand that
//! calls [`run_blocking`].

mod api;
mod assets;
mod compiler;
mod error;
mod guard;
mod options;
mod project;
mod state;
mod tools;
mod watch;

use anyhow::{Context, Result, bail};
use clap::Args;
use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use tokio::sync::{Notify, broadcast, mpsc};

/// First port tried when none is given. Unassigned by IANA and not used by the
/// usual dev servers (3000, 5173, 8000, 8080).
pub const DEFAULT_PORT: u16 = 7340;
const PORT_TRIES: u16 = 20;

#[derive(Args, Debug, Clone)]
pub struct ServeArgs {
    /// A .sloth file or a project folder (default: current folder)
    pub path: Option<PathBuf>,
    /// Port to listen on (default: first free port from 7340)
    #[arg(long, short)]
    pub port: Option<u16>,
    /// Do not open the browser
    #[arg(long)]
    pub no_open: bool,
}

pub fn run_blocking(args: ServeArgs) -> Result<()> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run(args))
}

pub async fn run(args: ServeArgs) -> Result<()> {
    let target = args.path.clone().unwrap_or_else(|| PathBuf::from("."));
    let target = target
        .canonicalize()
        .with_context(|| format!("cannot open {}", target.display()))?;
    let (root, initial) = if target.is_file() {
        if target.extension().and_then(|e| e.to_str()) != Some("sloth") {
            bail!("{} is not a .sloth file", target.display());
        }
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned());
        (target.parent().map(PathBuf::from).unwrap_or_default(), name)
    } else {
        (target, None)
    };

    let (std_listener, port) = bind(args.port)?;
    let token = format!("{:032x}", rand::random::<u128>());

    cleanup_stale_temp_dirs();
    let out_root = std::env::temp_dir().join(format!("sloth-serve-{}-{port}", std::process::id()));
    tokio::fs::create_dir_all(&out_root).await?;

    let (events, _) = broadcast::channel(64);
    let st = Arc::new(state::AppState {
        root: root.clone(),
        initial,
        token: token.clone(),
        allowed_hosts: vec![format!("127.0.0.1:{port}"), format!("localhost:{port}")],
        out_root: out_root.clone(),
        // The studio runs `sloth build` as a subprocess.
        // `SLOTH_BIN` overrides it (standalone dev binary, tests).
        compiler: compiler::Compiler::new(sloth_bin()?),
        events,
        build_lock: tokio::sync::Mutex::new(()),
        build_gen: AtomicU64::new(0),
        cancel_notify: Notify::new(),
        session: Mutex::new(state::Session::default()),
    });

    let (wtx, wrx) = mpsc::unbounded_channel::<watch::WatchItem>();
    let _watcher = watch::start(&root, wtx).context("cannot watch the project folder")?;
    tokio::spawn(watch::task(st.clone(), wrx));

    std_listener.set_nonblocking(true)?;
    let listener = tokio::net::TcpListener::from_std(std_listener)?;
    let url = format!("http://127.0.0.1:{port}/?token={token}");
    eprintln!(
        "Sloth Studio: {url}\nServing {} (Ctrl+C to stop)",
        root.display()
    );
    if !args.no_open {
        let _ = webbrowser::open(&url);
    }

    axum::serve(listener, api::router(st))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    let _ = tokio::fs::remove_dir_all(&out_root).await;
    Ok(())
}

/// Removes orphaned `sloth-serve-<pid>-<port>` temp folders older than 24h.
fn cleanup_stale_temp_dirs() {
    let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(86_400);
    for entry in rd.flatten() {
        let name = entry.file_name();
        let Some(s) = name.to_str() else { continue };
        if !s.starts_with("sloth-serve-") || s.starts_with("sloth-serve-test-") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() && meta.modified().is_ok_and(|m| m < cutoff) {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
}

/// Loopback only. Without `--port`, tries 7340..7360 and then lets the OS pick.
fn bind(port: Option<u16>) -> Result<(TcpListener, u16)> {
    let candidates: Vec<u16> = match port {
        Some(p) => vec![p],
        None => (DEFAULT_PORT..DEFAULT_PORT + PORT_TRIES)
            .chain([0])
            .collect(),
    };
    for p in candidates {
        if let Ok(l) = TcpListener::bind((Ipv4Addr::LOCALHOST, p)) {
            let actual = l.local_addr()?.port();
            return Ok((l, actual));
        }
    }
    bail!("port {} is already in use", port.unwrap_or(DEFAULT_PORT))
}

/// Ctrl+C everywhere, plus SIGTERM on Unix, so the temp folder is always removed.
async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = term.recv() => {}
            },
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// The `sloth` executable used to run build, check and the other commands.
fn sloth_bin() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("SLOTH_BIN") {
        return Ok(PathBuf::from(p));
    }
    let me = std::env::current_exe()?;
    if me.file_stem().is_some_and(|n| n == "sloth-serve") {
        let name = format!("sloth{}", std::env::consts::EXE_SUFFIX);
        let sibling = me.with_file_name(&name);
        // Falls back to PATH when `sloth` is not next to this binary.
        return Ok(if sibling.is_file() {
            sibling
        } else {
            PathBuf::from(name)
        });
    }
    Ok(me)
}
