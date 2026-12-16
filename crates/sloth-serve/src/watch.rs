// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! File watcher: tells the browser what changed, updates the file tree on
//! additions/removals, and rebuilds while ignoring self-writes from the API.

use crate::project;
use crate::state::{AppState, Ev, run_build};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

pub struct WatchItem {
    pub path: PathBuf,
    pub tree_mutated: bool,
}

fn relevant(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "sloth") || p.file_name().is_some_and(|n| n == "sloth.toml")
}

/// Starts watching `root`. Keep the returned watcher alive.
pub fn start(root: &Path, tx: UnboundedSender<WatchItem>) -> notify::Result<RecommendedWatcher> {
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        let tree_mutated = matches!(ev.kind, EventKind::Create(_) | EventKind::Remove(_));
        for p in ev.paths.into_iter().filter(|p| relevant(p)) {
            let _ = tx.send(WatchItem {
                path: p,
                tree_mutated,
            });
        }
    })?;
    w.watch(root, RecursiveMode::Recursive)?;
    Ok(w)
}

/// Groups bursts of events (editors write several times), filters out writes
/// originated by the studio API, announces external changes, and rebuilds.
pub async fn task(st: Arc<AppState>, mut rx: UnboundedReceiver<WatchItem>) {
    while let Some(first) = rx.recv().await {
        let mut changed = BTreeSet::from([first.path]);
        let mut tree_mutated = first.tree_mutated;

        loop {
            match tokio::time::timeout(Duration::from_millis(150), rx.recv()).await {
                Ok(Some(item)) => {
                    tree_mutated |= item.tree_mutated;
                    changed.insert(item.path);
                }
                Ok(None) => return,
                Err(_) => break,
            }
        }

        if tree_mutated {
            st.emit(Ev::TreeChanged);
        }

        let mut external_rels = Vec::new();
        for p in &changed {
            let Some(rel) = project::rel(&st.root, p) else {
                continue;
            };
            if let Ok(bytes) = tokio::fs::read(p).await {
                if st.is_self_write(&rel, &bytes) {
                    continue;
                }
            }
            external_rels.push(rel);
        }

        if external_rels.is_empty() {
            continue;
        }

        for r in &external_rels {
            st.emit(Ev::Changed(r.clone()));
        }

        let (target, opts) = {
            let s = st.session.lock().unwrap_or_else(|e| e.into_inner());
            let t = s.current.clone().or_else(|| {
                external_rels
                    .iter()
                    .find(|r| r.ends_with(".sloth"))
                    .cloned()
            });
            (t, s.opts.clone())
        };

        if let Some(t) = target {
            let _ = run_build(&st, &t, &opts).await;
        }
    }
}
