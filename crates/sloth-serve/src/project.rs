// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Project folder access. Every path coming from the browser goes through
//! [`resolve`], which keeps it inside the project root.

use crate::error::ApiError;
use std::path::{Component, Path, PathBuf};

const SKIP_DIRS: &[&str] = &["target", "node_modules"];
const MAX_DEPTH: usize = 6;
const MAX_FILES: usize = 1000;

/// All `.sloth` files under `root`, as sorted `/`-separated relative paths.
/// Hidden folders and symlinks are skipped.
pub fn list_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if depth < MAX_DEPTH && !SKIP_DIRS.contains(&name.as_str()) {
                    stack.push((e.path(), depth + 1));
                }
            } else if ft.is_file()
                && name.ends_with(".sloth")
                && let Some(r) = rel(root, &e.path())
            {
                out.push(r);
            }
        }
    }
    out.sort();
    out.truncate(MAX_FILES);
    out
}

/// `p` relative to `root`, with `/` separators.
pub fn rel(root: &Path, p: &Path) -> Option<String> {
    let r = p.strip_prefix(root).ok()?;
    Some(
        r.components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// Short stable id of a source path, used as the name of its output folder.
pub fn key(rel: &str) -> String {
    blake3::hash(rel.as_bytes()).to_hex().as_str()[..16].to_string()
}

/// Turns a relative path from the client into an absolute one inside `root`.
/// Only `.sloth` files are accepted. `..`, absolute paths and symlinks that
/// leave the root are rejected. `root` must already be canonical.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf, ApiError> {
    let p = Path::new(rel);
    if rel.is_empty()
        || rel.contains('\0')
        || p.is_absolute()
        || !p.components().all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(ApiError::bad("invalid path"));
    }
    if p.extension().and_then(|e| e.to_str()) != Some("sloth") {
        return Err(ApiError::bad("only .sloth files are allowed"));
    }
    let full = root.join(p);
    let checked = if full.exists() {
        full.canonicalize()
    } else {
        full.parent()
            .unwrap_or(root)
            .canonicalize()
            .map(|d| d.join(full.file_name().unwrap_or_default()))
    }
    .map_err(|_| ApiError::not_found("no such folder"))?;
    if !checked.starts_with(root) {
        return Err(ApiError::forbidden("path outside the project"));
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d =
            std::env::temp_dir().join(format!("sloth-serve-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        d.canonicalize().unwrap()
    }

    #[test]
    fn rejects_escapes_and_wrong_extensions() {
        let root = tmp("resolve");
        std::fs::write(root.join("a.sloth"), "x").unwrap();
        assert!(resolve(&root, "a.sloth").is_ok());
        assert!(resolve(&root, "sub/new.sloth").is_ok());
        assert!(resolve(&root, "../a.sloth").is_err());
        assert!(resolve(&root, "/etc/passwd.sloth").is_err());
        assert!(resolve(&root, "a.txt").is_err());
        assert!(resolve(&root, "").is_err());
        assert!(resolve(&root, "nope/x.sloth").is_err());
    }

    #[test]
    fn lists_sorted_and_skips_hidden() {
        let root = tmp("list");
        std::fs::write(root.join("b.sloth"), "").unwrap();
        std::fs::write(root.join("sub/a.sloth"), "").unwrap();
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(root.join(".git/h.sloth"), "").unwrap();
        assert_eq!(list_files(&root), ["b.sloth", "sub/a.sloth"]);
    }
}
