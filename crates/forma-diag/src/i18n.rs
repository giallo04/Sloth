//! i18n per i diagnostici: traduzioni italiane (§14, NFR-13).
//!
//! Solo resa testuale: il JSON resta in inglese (i consumer machine usano
//! `code`, per ADR-08). Quando una traduzione manca, [`localize`] ricade sul
//! testo inglese del diagnostico.

use crate::{Diagnostic, Severity};

/// Lingua per la resa testuale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    /// Inglese (default).
    #[default]
    En,
    /// Italiano.
    It,
}

impl Lang {
    /// Parsa `"en"` / `"it"` (accetta anche `"en-US"`, `"it-IT"`, stringa vuota → En).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "en" | "en-us" | "en_us" | "en-gb" | "en_gb" => Some(Lang::En),
            "it" | "it-it" | "it_it" => Some(Lang::It),
            _ => None,
        }
    }

    /// Risolve da `FORMA_LANG` (default: En).
    pub fn from_env() -> Self {
        std::env::var("FORMA_LANG")
            .ok()
            .and_then(|s| Lang::parse(&s))
            .unwrap_or_default()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
        }
    }
}

/// Restituisce `(message, help)` localizzati per `lang`; fallback all'inglese
/// del diagnostico quando non c'è una traduzione registrata per il `code`.
pub fn localize(d: &Diagnostic, lang: Lang) -> (String, String) {
    if lang == Lang::En {
        return (d.message.clone(), d.help.clone());
    }
    let (msg, help) = lookup_it(&d.code);
    (
        msg.map(str::to_string).unwrap_or_else(|| d.message.clone()),
        help.map(str::to_string).unwrap_or_else(|| d.help.clone()),
    )
}

/// Codici con traduzione italiana disponibile. La lista deve combaciare con
/// i rami di [`lookup_it`]; esposta per l'automazione di M-21.
pub fn translated_codes_it() -> &'static [&'static str] {
    &[
        "FRM-E1001",
        "FRM-E1002",
        "FRM-E4012",
        "FRM-E5001",
        "FRM-I5001",
        "FRM-W2001",
        "FRM-W3001",
        "FRM-W5201",
        "FRM-W5401",
        "FRM-E9910",
    ]
}

/// Traduzioni italiane dei codici con messaggio statico (nessuna
/// interpolazione). I codici con parametri saranno aggiunti in M-21 una volta
/// che i call site popolano `Diagnostic::data`.
fn lookup_it(code: &str) -> (Option<&'static str>, Option<&'static str>) {
    match code {
        "FRM-E1001" => (Some("carattere NUL nel sorgente"), None),
        "FRM-E1002" => (Some("carattere UTF-8 non valido nel sorgente"), None),
        "FRM-E4012" => (
            Some("numero senza unità; aggiungi `mm` (o `deg`, ecc.)"),
            Some("esempio: `10mm` invece di `10`"),
        ),
        "FRM-E5001" => (Some("nessuna `part` esportabile trovata nel file"), None),
        "FRM-I5001" => (Some("ipotesi registrata"), None),
        "FRM-W2001" => (
            Some("commento di documentazione `///` senza item successivo"),
            None,
        ),
        "FRM-E9910" => (
            Some("funzione della libreria standard non ancora implementata nel runtime"),
            Some("è un limite del compilatore, non del modello: vedi STATUS.md (M-25)"),
        ),
        "FRM-W3001" => (
            Some("il nome ombreggia un nome di primo livello o della prelude"),
            None,
        ),
        "FRM-W5201" => (Some("precondizione `expect` non soddisfatta"), None),
        "FRM-W5401" => (Some("chiave ignota nel blocco `meta`"), None),
        _ => (None, None),
    }
}

/// Tag di severità nella lingua scelta (in inglese resta l'identità).
pub fn severity_str(lang: Lang, s: Severity) -> &'static str {
    match (lang, s) {
        (Lang::En, Severity::Error) => "error",
        (Lang::En, Severity::Warning) => "warning",
        (Lang::En, Severity::Info) => "info",
        (Lang::It, Severity::Error) => "errore",
        (Lang::It, Severity::Warning) => "avviso",
        (Lang::It, Severity::Info) => "info",
    }
}
