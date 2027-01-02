// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Esportazione atomica multi-parte (M1 BR-05, D-04).
//!
//! Tutti i file si scrivono in `.sloth-tmp-<pid>-<ir_hash>` dentro la cartella di destinazione
//! (quindi nello stesso volume) e si rinominano solo quando sono tutti pronti. Se un rinomino
//! fallisce, i file già spostati tornano com'erano e i file precedenti restano intatti.
//! Il modulo non dipende dal resto del crate, così i test d'integrazione lo includono.

use std::fs;
use std::path::{Path, PathBuf};

/// Messaggio MSG-02: i file presenti non corrispondono al modello attuale.
pub const MSG_STALE_FILES: &str = "I file presenti vengono da una compilazione precedente.";

/// Errore di esportazione: percorso coinvolto e motivo.
#[derive(Debug)]
pub struct ExportError {
    pub path: PathBuf,
    pub reason: String,
}

/// Etichetta breve dei contenuti dell'IR: i primi 12 caratteri del primo `ir_hash` (o `none`).
pub fn ir_tag<'a>(hashes: impl IntoIterator<Item = &'a str>) -> String {
    hashes
        .into_iter()
        .next()
        .map(|h| h.chars().take(12).collect())
        .unwrap_or_else(|| "none".to_string())
}

/// Nome della cartella temporanea: `.sloth-tmp-<pid>-<ir_hash>`.
pub fn staging_dir_name(pid: u32, tag: &str) -> String {
    format!(".sloth-tmp-{pid}-{tag}")
}

/// `true` se in `out_dir` ci sono già file di una compilazione precedente (STL o `report.json`).
pub fn has_previous_outputs(out_dir: &Path) -> bool {
    let Ok(rd) = fs::read_dir(out_dir) else {
        return false;
    };
    rd.flatten().any(|e| {
        let n = e.file_name();
        let n = n.to_string_lossy();
        !n.starts_with(".sloth-tmp-") && (n == "report.json" || n.ends_with(".stl"))
    })
}

fn fail(path: &Path, e: impl std::fmt::Display) -> ExportError {
    ExportError {
        path: path.to_path_buf(),
        reason: e.to_string(),
    }
}

/// Scrive tutti i `files` (nome, contenuto) in `out_dir` in modo atomico.
/// In caso di errore la cartella di destinazione resta com'era e la cartella temporanea sparisce.
pub fn commit_atomic(
    out_dir: &Path,
    tag: &str,
    files: &[(String, Vec<u8>)],
) -> Result<(), ExportError> {
    fs::create_dir_all(out_dir).map_err(|e| fail(out_dir, e))?;
    let stage = out_dir.join(staging_dir_name(std::process::id(), tag));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).map_err(|e| fail(&stage, e))?;
    let result = stage_and_swap(out_dir, &stage, files);
    let _ = fs::remove_dir_all(&stage);
    result
}

fn stage_and_swap(
    out_dir: &Path,
    stage: &Path,
    files: &[(String, Vec<u8>)],
) -> Result<(), ExportError> {
    for (name, bytes) in files {
        let tmp = stage.join(name);
        fs::write(&tmp, bytes).map_err(|e| fail(&tmp, e))?;
    }
    // Rinomino con rollback: i file sostituiti si salvano nella cartella temporanea.
    let backup = stage.join(".backup");
    fs::create_dir_all(&backup).map_err(|e| fail(&backup, e))?;
    let mut done: Vec<(PathBuf, Option<PathBuf>)> = Vec::new(); // (destinazione, backup)
    for (i, (name, _)) in files.iter().enumerate() {
        let src = stage.join(name);
        let dst = out_dir.join(name);
        let mut saved = None;
        if dst.exists() {
            let bak = backup.join(format!("{i}"));
            if let Err(e) = fs::rename(&dst, &bak) {
                rollback(&done);
                return Err(fail(&dst, e));
            }
            saved = Some(bak);
        }
        if let Err(e) = fs::rename(&src, &dst) {
            if let Some(bak) = &saved {
                let _ = fs::rename(bak, &dst);
            }
            rollback(&done);
            return Err(fail(&dst, e));
        }
        done.push((dst, saved));
    }
    Ok(())
}

fn rollback(done: &[(PathBuf, Option<PathBuf>)]) {
    for (dst, saved) in done.iter().rev() {
        let _ = fs::remove_file(dst);
        if let Some(bak) = saved {
            let _ = fs::rename(bak, dst);
        }
    }
}
