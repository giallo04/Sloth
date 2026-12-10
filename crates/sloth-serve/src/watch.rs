//! File watcher: tells the browser what changed and rebuilds.

use crate::project;
use crate::state::{run_build, AppState, Ev};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

fn relevant(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "sloth") || p.file_name().is_some_and(|n| n == "sloth.toml")
}

/// Starts watching `root`. Keep the returned watcher alive.
pub fn start(root: &Path, tx: UnboundedSender<PathBuf>) -> notify::Result<RecommendedWatcher> {
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(ev) = res else { return };
        if matches!(ev.kind, EventKind::Access(_)) {
            return;
        }
        for p in ev.paths.into_iter().filter(|p| relevant(p)) {
            let _ = tx.send(p);
        }
    })?;
    w.watch(root, RecursiveMode::Recursive)?;
    Ok(w)
}

/// Groups bursts of events (editors write several times), announces them and
/// rebuilds the file the UI is working on.
pub async fn task(st: Arc<AppState>, mut rx: UnboundedReceiver<PathBuf>) {
    while let Some(first) = rx.recv().await {
        let mut changed = BTreeSet::from([first]);
        loop {
            match tokio::time::timeout(Duration::from_millis(150), rx.recv()).await {
                Ok(Some(p)) => {
                    changed.insert(p);
                }
                Ok(None) => return,
                Err(_) => break,
            }
        }
        let rels: Vec<String> = changed.iter().filter_map(|p| project::rel(&st.root, p)).collect();
        for r in &rels {
            st.emit(Ev::Changed(r.clone()));
        }
        let (target, opts) = {
            let s = st.session.lock().unwrap_or_else(|e| e.into_inner());
            let t = s.current.clone().or_else(|| rels.iter().find(|r| r.ends_with(".sloth")).cloned());
            (t, s.opts.clone())
        };
        if let Some(t) = target {
            let _ = run_build(&st, &t, &opts).await;
        }
    }
}
