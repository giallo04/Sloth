// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Sessioni transazionali di `sloth-mcp` (M4 US-04, BR-02, BR-03).
//!
//! * Sorgente e pila di annullamento vivono solo in memoria (BR-02): la sessione non
//!   scrive mai sul disco sorgente e non esporta file (BR-03).
//! * Il file sorgente (se noto) e' identificato dall'hash BLAKE3 dei suoi byte al momento
//!   dell'apertura; se cambia, le modifiche falliscono con `MSG-02`.
//! * Dopo 3 errori consecutivi la quarta modifica e' rifiutata con una richiesta di
//!   fermarsi (`AC-03`); `session.undo` riporta all'ultimo stato valido e sblocca.
//! * Una sessione inattiva per 30 minuti scade (`MSG-03`); il tempo arriva da un
//!   [`Clock`] iniettabile, cosi' i test non dormono.
//!
//! La valutazione e' delegata a un [`Evaluator`]: in produzione e' il binario `sloth`
//! (`inspect`/`check`), nei test un finto deterministico.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

/// Durata massima di inattivita' di una sessione.
pub const SESSION_TTL: Duration = Duration::from_secs(30 * 60);
/// Errori consecutivi dopo i quali le modifiche sono bloccate.
pub const MAX_CONSECUTIVE_ERRORS: u32 = 3;

/// MSG-02.
pub const MSG_CONFLICT: &str =
    "Il file è cambiato dopo l'apertura della sessione: riapri la sessione.";
/// MSG-03.
pub const MSG_EXPIRED: &str = "Sessione scaduta: riaprila con `session.open`.";

/// Sorgente del tempo (monotono), iniettabile.
pub trait Clock {
    fn now(&self) -> Duration;
}

/// Orologio reale basato su `Instant`.
pub struct SystemClock(std::time::Instant);

impl SystemClock {
    pub fn new() -> Self {
        SystemClock(std::time::Instant::now())
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// Esito della valutazione di un sorgente.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Outcome {
    pub ok: bool,
    /// Diagnostici (formato di `check`).
    pub diagnostics: Vec<Value>,
    /// Descrizione per parte (JSON di `inspect`), per calcolare le parti cambiate.
    pub parts: BTreeMap<String, Value>,
}

/// Valutatore di sorgenti e applicatore di `patch`.
pub trait Evaluator {
    fn evaluate(&mut self, source: &str) -> Outcome;
    /// Applica `patch <addr> <val>` al sorgente e restituisce il nuovo testo.
    fn patch(&mut self, source: &str, addr: &str, val: &str) -> Result<String, String>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionError {
    Unknown(String),
    Expired,
    Conflict,
    /// Tre errori consecutivi: fermarsi e interpellare la persona.
    Blocked(u32),
    Invalid(String),
    Io(String),
}

impl SessionError {
    pub fn message(&self) -> String {
        match self {
            SessionError::Unknown(id) => {
                format!("Sessione `{id}` inesistente: aprila con `session.open`.")
            }
            SessionError::Expired => MSG_EXPIRED.to_string(),
            SessionError::Conflict => MSG_CONFLICT.to_string(),
            SessionError::Blocked(n) => format!(
                "STOP: {n} modifiche consecutive fallite. Non riprovare alla cieca: usa `session.undo` o spiega il problema alla persona e chiedi come procedere."
            ),
            SessionError::Invalid(m) | SessionError::Io(m) => m.clone(),
        }
    }
}

struct Session {
    path: Option<PathBuf>,
    base_hash: Option<String>,
    source: String,
    last: Outcome,
    /// (sorgente precedente, esito precedente)
    undo: Vec<(String, Outcome)>,
    failures: u32,
    last_used: Duration,
}

/// Insieme delle sessioni aperte.
pub struct Sessions<C: Clock, E: Evaluator> {
    clock: C,
    eval: E,
    next: u64,
    open: BTreeMap<String, Session>,
}

fn hash_hex(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Differenza incrementale fra due esiti: parti cambiate e difetti nuovi/risolti.
pub fn incremental(prev: &Outcome, new: &Outcome) -> Value {
    let mut changed: Vec<&str> = Vec::new();
    for (k, v) in &new.parts {
        if prev.parts.get(k) != Some(v) {
            changed.push(k);
        }
    }
    for k in prev.parts.keys() {
        if !new.parts.contains_key(k) {
            changed.push(k);
        }
    }
    changed.sort_unstable();
    changed.dedup();
    let new_defects: Vec<&Value> = new
        .diagnostics
        .iter()
        .filter(|d| !prev.diagnostics.contains(d))
        .collect();
    let resolved = prev
        .diagnostics
        .iter()
        .filter(|d| !new.diagnostics.contains(d))
        .count();
    json!({
        "ok": new.ok,
        "parts_changed": changed,
        "new_defects": new_defects,
        "resolved_defects": resolved,
    })
}

impl<C: Clock, E: Evaluator> Sessions<C, E> {
    pub fn new(clock: C, eval: E) -> Self {
        Sessions {
            clock,
            eval,
            next: 0,
            open: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    fn touch(&mut self, id: &str) -> Result<&mut Session, SessionError> {
        let now = self.clock.now();
        let Some(s) = self.open.get_mut(id) else {
            return Err(SessionError::Unknown(id.to_string()));
        };
        if now.saturating_sub(s.last_used) > SESSION_TTL {
            self.open.remove(id);
            return Err(SessionError::Expired);
        }
        s.last_used = now;
        // Riborrow dopo la rimozione condizionata.
        self.open
            .get_mut(id)
            .ok_or_else(|| SessionError::Unknown(id.to_string()))
    }

    /// `session.open`: da `path` (legge il file, memorizza l'hash) oppure da `source`.
    pub fn session_open(
        &mut self,
        path: Option<PathBuf>,
        source: Option<String>,
    ) -> Result<Value, SessionError> {
        let (source, base_hash) = match (&path, source) {
            (Some(p), None) => {
                let bytes = std::fs::read(p)
                    .map_err(|e| SessionError::Io(format!("cannot read `{}`: {e}", p.display())))?;
                let h = hash_hex(&bytes);
                (String::from_utf8_lossy(&bytes).into_owned(), Some(h))
            }
            (_, Some(src)) => {
                let h = path
                    .as_ref()
                    .and_then(|p| std::fs::read(p).ok())
                    .map(|b| hash_hex(&b));
                (src, h)
            }
            (None, None) => {
                return Err(SessionError::Invalid(
                    "`session.open` richiede `path` o `source`".to_string(),
                ));
            }
        };
        let last = self.eval.evaluate(&source);
        self.next += 1;
        let id = format!("s{}", self.next);
        let now = self.clock.now();
        let report = json!({
            "session": id,
            "ok": last.ok,
            "base_hash": base_hash,
            "parts": last.parts.keys().collect::<Vec<_>>(),
            "diagnostics": last.diagnostics,
            "ttl_seconds": SESSION_TTL.as_secs(),
        });
        self.open.insert(
            id,
            Session {
                path,
                base_hash,
                source,
                last,
                undo: Vec::new(),
                failures: 0,
                last_used: now,
            },
        );
        Ok(report)
    }

    fn check_conflict(s: &Session) -> Result<(), SessionError> {
        if let (Some(p), Some(h)) = (&s.path, &s.base_hash) {
            match std::fs::read(p) {
                Ok(bytes) if &hash_hex(&bytes) == h => {}
                _ => return Err(SessionError::Conflict),
            }
        }
        Ok(())
    }

    fn apply(
        &mut self,
        id: &str,
        new_source: Result<String, String>,
    ) -> Result<Value, SessionError> {
        let s = self.touch(id)?;
        if s.failures >= MAX_CONSECUTIVE_ERRORS {
            return Err(SessionError::Blocked(s.failures));
        }
        Self::check_conflict(s)?;
        let new_source = match new_source {
            Ok(n) => n,
            Err(msg) => {
                s.failures += 1;
                return Err(SessionError::Invalid(msg));
            }
        };
        let src_before = s.source.clone();
        let outcome = self.eval.evaluate(&new_source);
        let s = self
            .open
            .get_mut(id)
            .ok_or_else(|| SessionError::Unknown(id.to_string()))?;
        let diff = incremental(&s.last, &outcome);
        if outcome.ok {
            s.failures = 0;
        } else {
            s.failures += 1;
        }
        let prev = std::mem::replace(&mut s.last, outcome);
        s.undo.push((src_before, prev));
        s.source = new_source;
        let mut report = diff;
        report["session"] = json!(id);
        report["failures"] = json!(s.failures);
        if s.failures >= MAX_CONSECUTIVE_ERRORS {
            report["note"] = json!(SessionError::Blocked(s.failures).message());
        }
        Ok(report)
    }

    /// `session.edit`: sostituzione di testo (`old` -> `new`, deve comparire una sola volta)
    /// oppure sostituzione dell'intero sorgente (`source`).
    pub fn session_edit(
        &mut self,
        id: &str,
        old: Option<&str>,
        new: Option<&str>,
        source: Option<&str>,
    ) -> Result<Value, SessionError> {
        let current = self.touch(id)?.source.clone();
        let next = match (old, new, source) {
            (_, _, Some(src)) => Ok(src.to_string()),
            (Some(o), Some(n), None) if !o.is_empty() => match current.matches(o).count() {
                1 => Ok(current.replacen(o, n, 1)),
                0 => Err("`old` non compare nel sorgente della sessione".to_string()),
                k => Err(format!("`old` compare {k} volte: rendilo univoco")),
            },
            _ => Err("`session.edit` richiede `old` e `new`, oppure `source`".to_string()),
        };
        self.apply(id, next)
    }

    /// `session.patch`: modifica chirurgica `patch <addr> <val>`.
    pub fn session_patch(
        &mut self,
        id: &str,
        addr: &str,
        val: &str,
    ) -> Result<Value, SessionError> {
        let current = self.touch(id)?.source.clone();
        let next = self.eval.patch(&current, addr, val);
        self.apply(id, next)
    }

    /// `session.undo`: torna allo stato precedente, con l'esito di prima.
    pub fn session_undo(&mut self, id: &str) -> Result<Value, SessionError> {
        let s = self.touch(id)?;
        let Some((src, outcome)) = s.undo.pop() else {
            return Err(SessionError::Invalid("niente da annullare".to_string()));
        };
        s.source = src;
        s.last = outcome;
        s.failures = 0;
        Ok(json!({
            "session": id,
            "ok": s.last.ok,
            "diagnostics": s.last.diagnostics,
            "undo_left": s.undo.len(),
        }))
    }

    /// `session.close`: restituisce il sorgente finale (mai scritto su disco, BR-03).
    pub fn session_close(&mut self, id: &str) -> Result<Value, SessionError> {
        let s = self.touch(id)?;
        Self::check_conflict(s)?;
        let report = json!({
            "session": id,
            "ok": s.last.ok,
            "source": s.source,
            "source_hash": hash_hex(s.source.as_bytes()),
            "note": "Nessun file scritto: applica il sorgente e chiudi con una build completa (M1).",
        });
        self.open.remove(id);
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Clone)]
    struct MockClock(Rc<Cell<u64>>);
    impl Clock for MockClock {
        fn now(&self) -> Duration {
            Duration::from_secs(self.0.get())
        }
    }

    /// Un sorgente e' valido se non contiene `BAD`; ogni parte e' una riga `part X: v`.
    struct Fake;
    impl Evaluator for Fake {
        fn evaluate(&mut self, source: &str) -> Outcome {
            let ok = !source.contains("BAD");
            let parts = source
                .lines()
                .filter_map(|l| l.strip_prefix("part "))
                .filter_map(|l| l.split_once(':'))
                .map(|(n, v)| (n.trim().to_string(), json!(v.trim())))
                .collect();
            let diagnostics = if ok {
                vec![]
            } else {
                vec![json!({"code": "SLO-E0001", "message": "bad"})]
            };
            Outcome {
                ok,
                diagnostics,
                parts,
            }
        }
        fn patch(&mut self, source: &str, addr: &str, val: &str) -> Result<String, String> {
            if source.contains(addr) {
                Ok(source.replacen(addr, val, 1))
            } else {
                Err(format!("indirizzo `{addr}` inesistente"))
            }
        }
    }

    fn make() -> (Sessions<MockClock, Fake>, Rc<Cell<u64>>) {
        let t = Rc::new(Cell::new(0));
        (Sessions::new(MockClock(t.clone()), Fake), t)
    }

    #[test]
    fn edit_returns_only_incremental_outcome() {
        let (mut s, _) = make();
        let id = s
            .session_open(None, Some("part A: 1\npart B: 2".into()))
            .unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        let r = s
            .session_edit(&id, Some("A: 1"), Some("A: 5"), None)
            .unwrap();
        assert_eq!(r["parts_changed"], json!(["A"]));
        assert_eq!(r["new_defects"], json!([]));
        assert_eq!(r["ok"], json!(true));
    }

    #[test]
    fn undo_restores_previous_state_and_outcome() {
        let (mut s, _) = make();
        let id = s.session_open(None, Some("part A: 1".into())).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        let r = s.session_edit(&id, Some("1"), Some("BAD"), None).unwrap();
        assert_eq!(r["ok"], json!(false));
        assert_eq!(r["new_defects"].as_array().map(Vec::len), Some(1));
        let u = s.session_undo(&id).unwrap();
        assert_eq!(u["ok"], json!(true));
        assert_eq!(u["diagnostics"], json!([]));
        assert_eq!(s.session_close(&id).unwrap()["source"], json!("part A: 1"));
    }

    #[test]
    fn blocked_after_three_consecutive_failures() {
        let (mut s, _) = make();
        let id = s.session_open(None, Some("part A: 1".into())).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        for _ in 0..3 {
            let _ = s.session_edit(&id, None, None, Some("BAD"));
        }
        let e = s
            .session_edit(&id, None, None, Some("part A: 9"))
            .unwrap_err();
        assert!(matches!(e, SessionError::Blocked(3)));
        assert!(e.message().starts_with("STOP"));
        // l'annullamento sblocca
        s.session_undo(&id).unwrap();
        assert!(s.session_edit(&id, None, None, Some("part A: 9")).is_ok());
    }

    #[test]
    fn ttl_expires_without_sleeping() {
        let (mut s, t) = make();
        let id = s.session_open(None, Some("part A: 1".into())).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        t.set(29 * 60);
        assert!(s.session_undo(&id).is_err()); // "niente da annullare", ma la sessione e' viva
        t.set(29 * 60 + 29 * 60); // 29 minuti dopo l'ultimo uso
        assert!(s.session_edit(&id, None, None, Some("part A: 2")).is_ok());
        t.set(29 * 60 + 29 * 60 + 31 * 60);
        let e = s.session_edit(&id, None, None, Some("x")).unwrap_err();
        assert_eq!(e, SessionError::Expired);
        assert_eq!(e.message(), MSG_EXPIRED);
        assert!(s.is_empty());
    }

    #[test]
    fn conflict_is_detected_through_the_blake3_of_the_file() {
        let dir = std::env::temp_dir().join(format!("sloth-mcp-sess-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("m.sloth");
        std::fs::write(&p, "part A: 1").unwrap();
        let (mut s, _) = make();
        let id = s.session_open(Some(p.clone()), None).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(s.session_edit(&id, Some("1"), Some("2"), None).is_ok());
        std::fs::write(&p, "part A: changed elsewhere").unwrap();
        let e = s.session_edit(&id, Some("2"), Some("3"), None).unwrap_err();
        assert_eq!(e, SessionError::Conflict);
        assert_eq!(e.message(), MSG_CONFLICT);
        assert_eq!(s.session_close(&id).unwrap_err(), SessionError::Conflict);
        // la sessione non ha mai scritto sul sorgente (BR-02)
        assert_eq!(
            std::fs::read_to_string(&p).unwrap(),
            "part A: changed elsewhere"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn patch_and_ambiguous_edit_report_clear_errors() {
        let (mut s, _) = make();
        let id = s
            .session_open(None, Some("part A: 1\npart B: 1".into()))
            .unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        let e = s.session_edit(&id, Some("1"), Some("2"), None).unwrap_err();
        assert!(e.message().contains("2 volte"));
        assert!(s.session_patch(&id, "A: 1", "A: 7").is_ok());
        let e = s.session_patch(&id, "zzz", "0").unwrap_err();
        assert!(e.message().contains("inesistente"));
    }

    #[test]
    fn unknown_session_is_an_error_and_close_writes_nothing() {
        let (mut s, _) = make();
        assert!(matches!(
            s.session_close("nope"),
            Err(SessionError::Unknown(_))
        ));
        let id = s.session_open(None, Some("part A: 1".into())).unwrap()["session"]
            .as_str()
            .unwrap()
            .to_string();
        let r = s.session_close(&id).unwrap();
        assert!(
            r["note"]
                .as_str()
                .is_some_and(|n| n.contains("Nessun file scritto"))
        );
        assert!(s.is_empty());
    }
}
