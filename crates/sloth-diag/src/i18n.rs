// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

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
    /// Parsa `"en"` / `"it"` (accetta anche `"en-US"`, `"it-IT"`, stringa vuota â†’ En).
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "en" | "en-us" | "en_us" | "en-gb" | "en_gb" => Some(Lang::En),
            "it" | "it-it" | "it_it" => Some(Lang::It),
            _ => None,
        }
    }

    /// Risolve da `SLOTH_LANG` (default: En).
    pub fn from_env() -> Self {
        std::env::var("SLOTH_LANG")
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
    let (msg, help) = lookup_it(&crate::canonical_code(&d.code));
    let help = match (help, catalog::entry(&d.code)) {
        (Some(h), _) => h.to_string(),
        (None, Some(e)) if d.help.is_empty() || d.help == e.en_help => e.it_help.to_string(),
        _ => d.help.clone(),
    };
    (
        msg.map(str::to_string).unwrap_or_else(|| d.message.clone()),
        help,
    )
}

/// Codici con traduzione italiana disponibile. La lista deve combaciare con
/// i rami di [`lookup_it`]; esposta per l'automazione di M-21.
pub fn translated_codes_it() -> &'static [&'static str] {
    &[
        "SLO-E1001",
        "SLO-E1002",
        "SLO-E4012",
        "SLO-E5001",
        "SLO-I5001",
        "SLO-W2001",
        "SLO-W5201",
        "SLO-E9910",
    ]
}

/// Traduzioni italiane dei codici con messaggio statico (nessuna
/// interpolazione). I codici con parametri saranno aggiunti in M-21 una volta
/// che i call site popolano `Diagnostic::data`.
fn lookup_it(code: &str) -> (Option<&'static str>, Option<&'static str>) {
    match code {
        "SLO-E1001" => (Some("carattere NUL nel sorgente"), None),
        "SLO-E1002" => (Some("carattere UTF-8 non valido nel sorgente"), None),
        "SLO-E4012" => (
            Some("numero senza unit\u{00e0}; aggiungi `mm` (o `deg`, ecc.)"),
            Some("esempio: `10mm` invece di `10`"),
        ),
        "SLO-E5001" => (Some("nessuna `part` esportabile trovata nel file"), None),
        "SLO-I5001" => (Some("ipotesi registrata"), None),
        "SLO-W2001" => (
            Some("commento di documentazione `///` senza item successivo"),
            None,
        ),
        "SLO-E9910" => (
            Some("funzione della libreria standard non ancora implementata nel runtime"),
            Some("è un limite del compilatore, non del modello: vedi Roadmap.md"),
        ),

        "SLO-W5201" => (Some("precondizione `expect` non soddisfatta"), None),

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

/// Catalogo dei `help` per codice (M-21). Il messaggio resta quello del call site
/// (spesso parametrico); qui si registra solo la guida all'autocorrezione.
/// `Diagnostic::new` lo usa come `help` iniziale; `with_help` lo sovrascrive.
pub mod catalog {
    /// Voce del catalogo: `help` inglese e italiano.
    pub struct Entry {
        pub code: &'static str,
        pub en_help: &'static str,
        pub it_help: &'static str,
    }

    impl Entry {
        /// Severita' del codice, derivata dalla stessa funzione di `Diagnostic::new`.
        pub fn severity(&self) -> crate::Severity {
            crate::Severity::for_code(self.code)
        }
    }

    const fn e(code: &'static str, en_help: &'static str, it_help: &'static str) -> Entry {
        Entry {
            code,
            en_help,
            it_help,
        }
    }

    pub static ENTRIES: &[Entry] = &[
        e(
            "SLO-E3410",
            "check the path in `use \"...\"`: it is relative to the file that contains the `use`, and the file must exist and be readable",
            "controlla il percorso in `use \"...\"`: \u{e8} relativo al file che contiene lo `use`, e il file deve esistere ed essere leggibile",
        ),
        e(
            "SLO-E3411",
            "the imported files include each other: remove one `use \"...\"` so that no file imports itself, directly or through other files",
            "i file importati si includono a vicenda: rimuovi uno `use \"...\"` in modo che nessun file importi se stesso, direttamente o tramite altri file",
        ),
        e(
            "SLO-E3412",
            "an imported library may only contain `fn`, `const` and `use`: move `part`, `assembly`, `plate`, `param`, `meta`, `process` and statements into the main file",
            "una libreria importata pu\u{f2} contenere solo `fn`, `const` e `use`: sposta `part`, `assembly`, `plate`, `param`, `meta`, `process` e le istruzioni nel file principale",
        ),
        e(
            "SLO-E3413",
            "write `use \"path.sloth\";`: every `fn` and `const` of the file becomes available; `as`, name lists and `::*` are not supported for files",
            "scrivi `use \"percorso.sloth\";`: ogni `fn` e `const` del file diventa disponibile; `as`, liste di nomi e `::*` non sono supportati per i file",
        ),
        e(
            "SLO-E6105",
            "the geometry kernel failed on this part: build it alone with `--only <part>` to isolate it; the message carries the kernel error",
            "il kernel geometrico \u{e8} fallito su questa parte: costruiscila da sola con `--only <parte>` per isolarla; il messaggio riporta l'errore del kernel",
        ),
        e(
            "SLO-E7001",
            "STL encoding failed for this part: build it alone with `--only <part>` and check its geometry; the message carries the encoder error",
            "codifica STL fallita per questa parte: costruiscila da sola con `--only <parte>` e controlla la geometria; il messaggio riporta l'errore dell'encoder",
        ),
        e(
            "SLO-E2003",
            "unclosed delimiter: add the matching closing `)`, `]` or `}`",
            "delimitatore non chiuso: aggiungi la parentesi di chiusura `)`, `]` o `}` corrispondente",
        ),
        e(
            "SLO-E2004",
            "reserved keyword used as a name: rename the identifier",
            "parola riservata usata come nome: rinomina l'identificatore",
        ),
        e(
            "SLO-E2005",
            "identifier longer than 64 characters: shorten it",
            "identificatore pi\u{f9} lungo di 64 caratteri: accorcialo",
        ),
        e(
            "SLO-E2006",
            "`unit` goes right after `sloth 2.0;` and accepts only `mm` or `cm`",
            "`unit` va subito dopo `sloth 2.0;` e accetta solo `mm` o `cm`",
        ),
        e(
            "SLO-E2007",
            "this file cannot be migrated automatically: keep the unit suffixes and write `sloth 2.0;` by hand",
            "questo file non si migra in automatico: tieni i suffissi e scrivi `sloth 2.0;` a mano",
        ),
        e(
            "SLO-E2008",
            "invalid color literal: write `#RRGGBB` or `#RRGGBBAA` in a `sloth 2.0;` file",
            "letterale di colore non valido: scrivi `#RRGGBB` o `#RRGGBBAA` in un file `sloth 2.0;`",
        ),
        e(
            "SLO-E2009",
            "`.at` takes 1 to 3 values (`.at(x, y, z)`), `x:`/`y:`/`z:`, a list or `by:`",
            "`.at` accetta da 1 a 3 valori (`.at(x, y, z)`), `x:`/`y:`/`z:`, una lista o `by:`",
        ),
        e(
            "SLO-E2012",
            "invalid `rows { ... }` table: rows of numbers with the same count, separated by `;`",
            "tabella `rows { ... }` non valida: righe di numeri, tutte con lo stesso numero di valori, separate da `;`",
        ),
        e(
            "SLO-E2013",
            "`rows { ... }` needs `sloth 2.0;`: write it first or use a list of lists",
            "`rows { ... }` richiede `sloth 2.0;`: scrivilo prima oppure usa una lista di liste",
        ),
        e(
            "SLO-E2014",
            "`.rot` takes `x:`/`y:`/`z:`, a 3-element list, or `by:`",
            "`.rot` accetta `x:`/`y:`/`z:`, una lista di 3 elementi o `by:`",
        ),
        e(
            "SLO-D0001",
            "deprecated 1.x alias: it still works, write the 2.0 form shown in the message",
            "alias 1.x deprecato: funziona ancora, scrivi la forma 2.0 indicata nel messaggio",
        ),
        e(
            "SLO-I0002",
            "nested prefix transforms have an equivalent chain with the same tree",
            "trasformazioni prefisse annidate hanno una catena equivalente con lo stesso albero",
        ),
        e(
            "SLO-I0003",
            "this table weighs 500 lexical tokens or more",
            "questa tabella pesa 500 token lessicali o piu'",
        ),
        e(
            "SLO-E2017",
            "1.x trap: `cylinder` takes `d:`/`r:` by name and `ellipse` takes radii",
            "trappola 1.x: `cylinder` vuole `d:`/`r:` per nome e `ellipse` vuole i raggi",
        ),
        e(
            "SLO-E2018",
            "invalid or empty selector: use top, bottom, left, right, front, back, vertical, horizontal, outer, inner, convex, concave",
            "selettore non valido o vuoto: usa top, bottom, left, right, front, back, vertical, horizontal, outer, inner, convex, concave",
        ),
        e(
            "SLO-E2019",
            "invalid ramp: nodes are numbers in (0, 1), increasing, on a parameter that can vary",
            "rampa non valida: i nodi sono numeri in (0, 1), crescenti, su un parametro che puo' variare",
        ),
        e(
            "SLO-E2021",
            "this primitive is ambiguous here: say whether you need a solid or a field",
            "questa primitiva e' ambigua qui: indica se serve un solido o un campo",
        ),
        e(
            "SLO-E2022",
            "invalid intent operation: check the argument named in the message",
            "operazione a intento non valida: controlla l'argomento indicato nel messaggio",
        ),
        e(
            "SLO-E2016",
            "`repeat` takes exactly one layout: `around:`, `step:`, `along:`, `on:`, `at:` or `within:`",
            "`repeat` accetta un solo layout: `around:`, `step:`, `along:`, `on:`, `at:` o `within:`",
        ),
        e(
            "SLO-E2015",
            "`sym <axis> { ... }` requires `sloth 2.0;` and axis `x`, `y` or `z`",
            "`sym <asse> { ... }` richiede `sloth 2.0;` e asse `x`, `y` o `z`",
        ),
        e(
            "SLO-E2010",
            "non-associative operators (e.g. comparisons) cannot be chained: add parentheses",
            "gli operatori non associativi (es. i confronti) non si possono concatenare: aggiungi le parentesi",
        ),
        e(
            "SLO-E2020",
            "value discarded by `;`: bind it with `let` or return it as the last expression without `;`",
            "valore scartato da `;`: legalo con `let` oppure restituiscilo come ultima espressione senza `;`",
        ),
        e(
            "SLO-E2030",
            "this block must end with a value expression, without `;`",
            "questo blocco deve terminare con un'espressione di valore, senza `;`",
        ),
        e(
            "SLO-E2031",
            "`assembly` and `plate` blocks end with statements (`instance`, `place`, `assert`...), not with a value: remove the final expression",
            "i blocchi `assembly` e `plate` terminano con istruzioni (`instance`, `place`, `assert`...), non con un valore: togli l'espressione finale",
        ),
        e(
            "SLO-E2042",
            "`instance` is only allowed inside `assembly`; in a `plate` use `place`",
            "`instance` \u{e8} ammesso solo dentro `assembly`; in una `plate` usa `place`",
        ),
        e(
            "SLO-E2060",
            "nesting depth limit (64) exceeded: split the expression into `let` bindings or functions",
            "superato il limite di annidamento (64): dividi l'espressione in `let` o funzioni",
        ),
        e(
            "SLO-E3003",
            "duplicate top-level name: rename one of the two items",
            "nome di primo livello duplicato: rinomina uno dei due elementi",
        ),
        e(
            "SLO-E3004",
            "duplicate name in the same scope: rename it or remove the repeated `let`",
            "nome duplicato nello stesso ambito: rinominalo o elimina il `let` ripetuto",
        ),
        e(
            "SLO-E3005",
            "this name belongs to the standard library prelude: choose another name",
            "questo nome appartiene alla prelude della libreria standard: scegline un altro",
        ),
        e(
            "SLO-E3006",
            "two exportable items differ only in letter case: use clearly different names",
            "due elementi esportabili differiscono solo per maiuscole/minuscole: usa nomi chiaramente diversi",
        ),
        e(
            "SLO-E3101",
            "recursion is not allowed in Sloth: rewrite with `for` or a non-recursive function",
            "la ricorsione non \u{e8} ammessa in Sloth: riscrivi con `for` o con una funzione non ricorsiva",
        ),
        e(
            "SLO-E3403",
            "unknown standard library module: check the name in `use std::<module>::*;`",
            "modulo della libreria standard sconosciuto: controlla il nome in `use std::<modulo>::*;`",
        ),
        e(
            "SLO-E4020",
            "unknown fastener size: use one of the sizes listed in the message, e.g. \"M3\"",
            "misura di vite sconosciuta: usa una di quelle elencate nel messaggio, es. \"M3\"",
        ),
        e(
            "SLO-E4051",
            "`tol` takes either `pm` or `plus`/`minus`, not both",
            "`tol` accetta `pm` oppure `plus`/`minus`, non entrambi",
        ),
        e(
            "SLO-E4016",
            "one name is used with two different quantities: add the unit where it is used or use two names",
            "lo stesso nome \u{e8} usato con due grandezze diverse: aggiungi l'unit\u{e0} o usa due nomi",
        ),
        e(
            "SLO-E4017",
            "a number without unit declared in another file: add `mm` or `deg` where it is declared, or annotate its type",
            "numero senza unit\u{e0} dichiarato in un altro file: aggiungi `mm` o `deg` dove \u{e8} dichiarato, o annota il tipo",
        ),
        e(
            "SLO-E4090",
            "an empty list needs a type annotation, e.g. `let xs: List<Length> = [];`",
            "una lista vuota richiede un'annotazione di tipo, es. `let xs: List<Length> = [];`",
        ),
        e(
            "SLO-E4202",
            "a `part` must return a body: do not return a void cutter, subtract it from a body instead",
            "una `part` deve restituire un body: non restituire un cutter void, sottrailo da un body",
        ),
        e(
            "SLO-E5402",
            "parameter value out of its declared range: pick a value inside `in lo..=hi`",
            "valore del parametro fuori dall'intervallo dichiarato: scegli un valore dentro `in lo..=hi`",
        ),
        e(
            "SLO-E5404",
            "invalid `--set` value: use `--set name=value`, with a unit for quantities (e.g. `wall=2.4mm`)",
            "valore di `--set` non valido: usa `--set nome=valore`, con l'unit\u{e0} per le grandezze (es. `wall=2.4mm`)",
        ),
        e(
            "SLO-E6106",
            "geometry kernel unavailable: use `--kernel auto` or `manifold` (the build must include the `manifold` feature)",
            "kernel geometrico non disponibile: usa `--kernel auto` o `manifold` (la build deve includere la feature `manifold`)",
        ),
        e(
            "SLO-E9001",
            "evaluation step limit exceeded: simplify the model or raise `max_steps` (`--limit`, `[limits]` in sloth.toml)",
            "limite di passi di valutazione superato: semplifica il modello o alza `max_steps` (`--limit`, `[limits]` in sloth.toml)",
        ),
        e(
            "SLO-E9003",
            "triangle limit exceeded for a part or for the plate: simplify the model, place fewer parts or raise `max_triangles` (`--limit`, `[limits]` in sloth.toml)",
            "limite di triangoli superato per un pezzo o per il piatto: semplifica il modello, metti meno pezzi o alza `max_triangles` (`--limit`, `[limits]` in sloth.toml)",
        ),
        e(
            "SLO-E2002",
            "expected `;`: terminate the statement with a semicolon",
            "atteso `;`: termina l'istruzione con un punto e virgola",
        ),
        e(
            "SLO-E2011",
            "wrap a record literal used in an `if`/`for`/`where` condition in parentheses: `({ ... })`",
            "racchiudi tra parentesi un letterale record usato in una condizione `if`/`for`/`where`: `({ ... })`",
        ),
        e(
            "SLO-E3001",
            "undefined name: check the spelling, or declare it with `let`, `const` or `param`, or import it with `use std::...::*;`",
            "nome non definito: controlla l'ortografia, dichiaralo con `let`, `const` o `param`, oppure importalo con `use std::...::*;`",
        ),
        e(
            "SLO-E4004",
            "`sqrt` needs even dimension exponents (e.g. an Area gives a Length); `sqrt` of a Length is not allowed",
            "`sqrt` richiede esponenti di dimensione pari (es. un'Area d\u{e0} una Length): `sqrt` di una Length non \u{e8} ammessa",
        ),
        e(
            "SLO-E5111",
            "`sum` of an empty list: make sure the list has at least one element",
            "`sum` di una lista vuota: assicurati che la lista abbia almeno un elemento",
        ),
        e(
            "SLO-E5120",
            "`range` step must not be zero",
            "il passo di `range` non pu\u{f2} essere zero",
        ),
        e(
            "SLO-E5302",
            "this `process` field expects a string: put the value in quotes, e.g. `material: \"pla\"`",
            "questo campo di `process` vuole una stringa: metti il valore tra virgolette, es. `material: \"pla\"`",
        ),
        e(
            "SLO-E9002",
            "loop iteration limit exceeded: reduce the iterations or raise `max_loop_iterations` (`--limit`, `[limits]` in sloth.toml)",
            "limite di iterazioni superato: riduci le iterazioni o alza `max_loop_iterations` (`--limit`, `[limits]` in sloth.toml)",
        ),
        e(
            "SLO-E9004",
            "evaluation time limit exceeded: simplify the model or raise `timeout_ms` (`--limit`, `[limits]` in sloth.toml)",
            "limite di tempo di valutazione superato: semplifica il modello o alza `timeout_ms` (`--limit`, `[limits]` in sloth.toml)",
        ),
        e(
            "SLO-E2001",
            "a keyword or reserved word cannot be used as a name: rename it; also check the `sloth 1.2;` header and the `, \"msg\"` / `-> Type` parts",
            "una parola chiave o riservata non pu\u{f2} essere un nome: rinominala; controlla anche l'header `sloth 1.2;` e le parti `, \"msg\"` / `-> Tipo`",
        ),
        e(
            "SLO-E2040",
            "`print { ... }` is allowed only directly in the body of a `part`",
            "`print { ... }` \u{e8} ammesso solo direttamente nel corpo di una `part`",
        ),
        e(
            "SLO-E2041",
            "at most one `print { ... }` per `part`: merge the fields",
            "al massimo un `print { ... }` per `part`: unisci i campi",
        ),
        e(
            "SLO-E3002",
            "function not defined: check the name and the `use std::...::*;` lines",
            "funzione non definita: controlla il nome e le righe `use std::...::*;`",
        ),
        e(
            "SLO-E4001",
            "incompatible operand types or dimensions (e.g. Length + Angle, 5mm == 5): add the unit or convert",
            "tipi o dimensioni incompatibili (es. Length + Angle, 5mm == 5): aggiungi l'unit\u{e0} o converti",
        ),
        e(
            "SLO-E4003",
            "dimension exponent out of range after the operation",
            "esponente di dimensione fuori intervallo dopo l'operazione",
        ),
        e(
            "SLO-E4010",
            "wrong argument or operand type: check the signature of the function",
            "tipo di argomento o operando errato: controlla la firma della funzione",
        ),
        e(
            "SLO-E4013",
            "invalid value for an enumerated argument (e.g. align, join, orient)",
            "valore non valido per un argomento enumerato (es. align, join, orient)",
        ),
        e(
            "SLO-E4014",
            "`{ ..base }` needs a record as the base: bind a record first (`let base = { a: 1mm };`) and spread that",
            "`{ ..base }` richiede un record come base: legane prima uno (`let base = { a: 1mm };`) e fai lo spread di quello",
        ),
        e(
            "SLO-E4015",
            "the `match` may not cover every value: add a final arm `_ => ...` (or a name without guard); for booleans, handle both `true` and `false`",
            "il `match` potrebbe non coprire ogni valore: aggiungi un braccio finale `_ => ...` (o un nome senza guardia); per i booleani gestisci sia `true` sia `false`",
        ),
        e(
            "SLO-E4030",
            "required argument missing (e.g. size, or `d`/`r`)",
            "argomento obbligatorio mancante (es. size, oppure `d`/`r`)",
        ),
        e(
            "SLO-E4040",
            "unknown field: Frame has no accessible fields, BBox has min/max/size/center",
            "campo inesistente: Frame non ha campi accessibili, BBox ha min/max/size/center",
        ),
        e(
            "SLO-E4201",
            "`+` needs the same role (body+body or void+void): subtract voids with `-`",
            "`+` richiede lo stesso ruolo (body+body o void+void): sottrai i void con `-`",
        ),
        e(
            "SLO-E4203",
            "`union`/`hull` cannot mix `body` and `void` solids: subtract voids with `-` or make them all the same role",
            "`union`/`hull` non possono mescolare solidi `body` e `void`: sottrai i void con `-` o usa lo stesso ruolo",
        ),
        e(
            "SLO-E5102",
            "division or remainder by zero",
            "divisione o resto per zero",
        ),
        e(
            "SLO-E5103",
            "`sqrt` of a negative number",
            "`sqrt` di un numero negativo",
        ),
        e(
            "SLO-E5110",
            "index out of range in `slice(list, a, b)`",
            "indice fuori intervallo in `slice(lista, a, b)`",
        ),
        e(
            "SLO-E5201",
            "an `assert` failed: fix the model or the condition",
            "un `assert` \u{e8} fallito: correggi il modello o la condizione",
        ),
        e(
            "SLO-W5201",
            "an `expect` failed: evaluation continues; fix the model or the condition",
            "un `expect` \u{e8} fallito: la valutazione prosegue; correggi il modello o la condizione",
        ),
        e(
            "SLO-I5001",
            "assumption recorded in the report: nothing to fix",
            "ipotesi registrata nel report: nulla da correggere",
        ),
        e(
            "SLO-E5310",
            "builtin error: read the message; check values (> 0, ranges) and the signature",
            "errore di un builtin: leggi il messaggio; controlla i valori (> 0, intervalli) e la firma",
        ),
        e(
            "SLO-E5311",
            "unknown named argument (it used to be ignored silently): use the names from the guide, e.g. `head:` not `kind:`",
            "argomento con nome sconosciuto: usa i nomi della guida, es. `head:` e non `kind:`",
        ),
        e(
            "SLO-E5315",
            "too many positional arguments: pass the extra ones by name or remove them",
            "troppi argomenti posizionali: passa i restanti per nome o rimuovili",
        ),
        e(
            "SLO-E5312",
            "duplicate named argument: pass each name once",
            "argomento con nome duplicato: passa ogni nome una sola volta",
        ),
        e(
            "SLO-E5313",
            "missing required argument: check the signature",
            "argomento obbligatorio mancante: controlla la firma",
        ),
        e(
            "SLO-E5314",
            "invalid argument value or combination: read the message (for example `wall` too large for `hollow(open:)`, or `join` on a solid)",
            "valore o combinazione di argomenti non valida: leggi il messaggio (per esempio `wall` troppo grande per `hollow(open:)`, o `join` su un solido)",
        ),
        e(
            "SLO-E5320",
            "mesh file not readable or path not allowed: use a path relative to the .sloth file, without `..`",
            "file mesh non leggibile o percorso non ammesso: usa un percorso relativo al file .sloth, senza `..`",
        ),
        e(
            "SLO-E5321",
            "unrecognized mesh format: `mesh` reads binary STL, ASCII STL and OBJ",
            "formato mesh non riconosciuto: `mesh` legge STL binario, STL ASCII e OBJ",
        ),
        e(
            "SLO-E5322",
            "invalid mesh: it must be a closed solid with consistent face orientation; repair it in the modelling tool",
            "mesh non valida: deve essere un solido chiuso con orientamento coerente delle facce; riparala nel programma di modellazione",
        ),
        e(
            "SLO-E5323",
            "mesh too large: reduce the triangles or raise the limit with `--limit max_triangles=N`",
            "mesh troppo grande: riduci i triangoli o alza il limite con `--limit max_triangles=N`",
        ),
        e(
            "SLO-E5330",
            "field grid too large: use `quality: \"draft\"` or a larger `cell`, or raise the limit with `--limit max_cells=N` (`[limits]` in sloth.toml)",
            "griglia del campo troppo grande: usa `quality: \"draft\"` o una `cell` piu' grande, oppure alza il limite con `--limit max_cells=N` (`[limits]` in sloth.toml)",
        ),
        e(
            "SLO-E5332",
            "invalid field parameter: radii, `k`, `cell`, `by`, `wall`, `period` and `thickness` must be finite and greater than 0 (`amp` may be 0); `move` takes a `Vec3` of lengths",
            "parametro del campo non valido: raggi, `k`, `cell`, `by`, `wall`, `period` e `thickness` devono essere finiti e maggiori di 0 (`amp` puo' essere 0); `move` vuole un `Vec3` di lunghezze",
        ),
        e(
            "SLO-E5340",
            "invalid color value: `rgb` channels must be integers in 0..=255, and `paint` needs a solid and a color with alpha > 0",
            "valore di colore non valido: i canali di `rgb` sono interi in 0..=255, e `paint` vuole un solido e un colore con alpha > 0",
        ),
        e(
            "SLO-E5341",
            "invalid hex color: use \"#RRGGBB\" or \"#RRGGBBAA\" (hex digits only, with the leading #)",
            "colore esadecimale non valido: usa \"#RRGGBB\" o \"#RRGGBBAA\" (solo cifre esadecimali, con il # iniziale)",
        ),
        e(
            "SLO-E5342",
            "invalid `mix` or `palette` argument: `t` must be in 0..=1, and a palette needs a non-empty list of colors",
            "argomento di `mix` o `palette` non valido: `t` deve essere in 0..=1 e una palette vuole una lista non vuota di colori",
        ),
        e(
            "SLO-E5343",
            "invalid `oklch` argument: `l` must be in 0..=1 and `c` must be finite and >= 0",
            "argomento di `oklch` non valido: `l` deve essere in 0..=1 e `c` finito e >= 0",
        ),
        e(
            "SLO-W5344",
            "the part has colors but STL cannot store them: export with `--export 3mf` to keep them",
            "la parte ha dei colori ma l'STL non puo' contenerli: esporta con `--export 3mf` per mantenerli",
        ),
        e(
            "SLO-E6104",
            "self-intersecting polygon: reorder the points so edges do not cross",
            "poligono auto-intersecante: riordina i punti in modo che i lati non si incrocino",
        ),
        e(
            "SLO-E9901",
            "the final mesh has open (free) edges, so it is not a closed solid: no file is exported; the message gives the part, the number of edges and the area in mm; build the part alone with `--only <part>` and check faces or edges that only touch and zero-thickness walls; `--allow-open-mesh` exports it anyway to inspect it",
            "la mesh finale ha spigoli aperti (bordi liberi), quindi non \u{e8} un solido chiuso: nessun file viene esportato; il messaggio d\u{e0} la parte, il numero di spigoli e la zona in mm; costruisci la parte da sola con `--only <parte>` e controlla facce o spigoli che si toccano soltanto e pareti di spessore nullo; `--allow-open-mesh` la esporta comunque per ispezionarla",
        ),
        e(
            "SLO-E9902",
            "the final mesh has non-manifold edges (an edge shared by more than two faces): no file is exported; typical of two solids that only touch along an edge; overlap them a little or merge them with `+`",
            "la mesh finale ha spigoli non-manifold (uno spigolo condiviso da pi\u{f9} di due facce): nessun file viene esportato; tipico di due solidi che si toccano solo lungo uno spigolo; sovrapponili un poco o uniscili con `+`",
        ),
        e(
            "SLO-E9903",
            "the final mesh intersects itself (non-adjacent triangles cross each other): no file is exported; typical of overlapping shells that were not united; combine them with `+` or `-`",
            "la mesh finale si interseca da sola (triangoli non adiacenti si attraversano): nessun file viene esportato; tipico di gusci sovrapposti non uniti; combinali con `+` o `-`",
        ),
        e(
            "SLO-E9904",
            "the final mesh has degenerate triangles (area below 1e-9 mm\u{b2}): no file is exported; features thinner than the mesh resolution produce them; make them thicker or remove them",
            "la mesh finale ha triangoli degeneri (area sotto 1e-9 mm\u{b2}): nessun file viene esportato; li producono dettagli pi\u{f9} sottili della risoluzione della mesh; ispessiscili o toglili",
        ),
        e(
            "SLO-E9905",
            "the final mesh has inconsistent or inverted face orientation (normals point inward or disagree between neighbouring faces): no file is exported; typical of a mirrored or hand-built solid; if it comes from a plain builtin call it is a compiler bug, please report it with the source",
            "la mesh finale ha l'orientamento delle facce incoerente o invertito (le normali puntano verso l'interno o discordano tra facce vicine): nessun file viene esportato; tipico di un solido specchiato o costruito a mano; se nasce da una normale chiamata a un builtin \u{e8} un bug del compilatore, segnalalo con il sorgente",
        ),
        e(
            "SLO-E9906",
            "the part produced no geometry (empty mesh): no file is exported, not even with `--allow-open-mesh`; check that the part returns a solid and that booleans do not remove everything",
            "la parte non ha prodotto geometria (mesh vuota): nessun file viene esportato, nemmeno con `--allow-open-mesh`; controlla che la parte restituisca un solido e che le booleane non tolgano tutto",
        ),
        e(
            "SLO-W9900",
            "a defective mesh was exported because of `--allow-open-mesh`: check it before printing; remove the flag to make the defect an error again; `--lenient` never enables this export",
            "\u{e8} stata esportata una mesh difettosa per `--allow-open-mesh`: controllala prima di stampare; togli il flag per riavere l'errore; `--lenient` non abilita mai questa esportazione",
        ),
        e(
            "SLO-W5301",
            "unknown field in `process`/`print`: ignored; check the allowed field names",
            "campo sconosciuto in `process`/`print`: ignorato; controlla i nomi ammessi",
        ),
        e(
            "SLO-W9903",
            "disconnected fragments smaller than one grid cell (volume < cell^3) were dropped from a field solid; use a finer `cell` or `quality` if they were intended",
            "frammenti disconnessi pi\u{f9} piccoli di una cella della griglia (volume < cell^3) scartati da un solido da campo; usa una `cell` o una `quality` pi\u{f9} fine se erano voluti",
        ),
        e(
            "SLO-E4052",
            "tolerances must not be negative: give `pm`, or `plus` and `minus`, as values >= 0",
            "le tolleranze non possono essere negative: usa `pm`, oppure `plus` e `minus`, con valori >= 0",
        ),
        e(
            "SLO-E7002",
            "the source file could not be read: check that the path exists, is a file and is readable",
            "il file sorgente non pu\u{f2} essere letto: controlla che il percorso esista, sia un file e sia leggibile",
        ),
        e(
            "SLO-E7003",
            "the output could not be written: check that the directory exists, is writable and has free space; the message carries the I/O error",
            "l'output non pu\u{f2} essere scritto: controlla che la cartella esista, sia scrivibile e abbia spazio libero; il messaggio riporta l'errore di I/O",
        ),
        e(
            "SLO-E8001",
            "invalid command-line option or environment value (for example `SLOTH_KERNEL` must be `auto` or `manifold`): read the message for the accepted values",
            "opzione da riga di comando o valore d'ambiente non valido (per esempio `SLOTH_KERNEL` deve essere `auto` o `manifold`): leggi il messaggio per i valori accettati",
        ),
    ];

    /// Cerca la voce di un codice (`SLO-Exxxx`, alias `FRM-Exxxx`).
    pub fn entry(code: &str) -> Option<&'static Entry> {
        let code = crate::canonical_code(code);
        ENTRIES.iter().find(|x| x.code == code)
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::{catalog, translated_codes_it};
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Codici del lexer: il `help` e' impostato dal call site (fixture in `tests/diag`).
    const SELF_DOCUMENTED: &[&str] = &[
        "E1003", "E1004", "E1005", "E1006", "E1007", "E1008", "P0001", "P0002", "P0003", "P0004",
        "P0005", "P0006", "P0007", "P0008", "P0009", "P0010", "P0011",
    ];

    /// Codici usati nel sorgente e non ancora registrati (M-21): la lista deve solo accorciarsi.
    const NOT_YET_REGISTERED: &[&str] = &[];

    /// Sorgente di produzione: toglie ogni elemento marcato `#[cfg(test)]` (modulo con corpo,
    /// `mod x;` o `use ...;`) senza scartare il codice che lo segue.
    fn production_source(full: &[u8]) -> Vec<u8> {
        let marker: &[u8] = b"#[cfg(test)]";
        let mut out = Vec::with_capacity(full.len());
        let mut i = 0;
        while i < full.len() {
            if full[i..].starts_with(marker) {
                let mut j = i + marker.len();
                let mut depth = 0usize;
                while j < full.len() {
                    match full[j] {
                        b'{' => depth += 1,
                        b'}' => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                j += 1;
                                let mut k = j;
                                while k < full.len() && full[k].is_ascii_whitespace() {
                                    k += 1;
                                }
                                if k < full.len() && full[k] == b';' {
                                    j = k + 1;
                                }
                                break;
                            }
                        }
                        b';' if depth == 0 => {
                            j += 1;
                            break;
                        }
                        _ => {}
                    }
                    j += 1;
                }
                i = j;
            } else {
                out.push(full[i]);
                i += 1;
            }
        }
        out
    }

    fn walk(dir: &Path, out: &mut BTreeSet<String>, skip_i18n: bool) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                walk(&p, out, skip_i18n);
            } else if p.extension().is_some_and(|x| x == "rs")
                && !(skip_i18n && p.file_name().is_some_and(|n| n == "i18n.rs"))
            {
                let Ok(full) = std::fs::read(&p) else {
                    continue;
                };
                // Solo codice di produzione: i moduli di test usano codici finti
                // (es. `E9999`, `P0011`) per provare il rifiuto dei codici sconosciuti.
                let src = production_source(&full);
                for w in src.windows(11) {
                    if w[0] == b'"'
                        && w[1..5] == *b"SLO-"
                        && matches!(w[5], b'E' | b'W' | b'I' | b'P' | b'D')
                        && w[6..10].iter().all(u8::is_ascii_digit)
                        && matches!(w[10], b'"' | b':')
                    {
                        out.insert(String::from_utf8_lossy(&w[1..10]).into_owned());
                    }
                }
                for w in src.windows(7) {
                    if w[0] == b'"'
                        && matches!(w[1], b'E' | b'W' | b'I' | b'P' | b'D')
                        && w[2..6].iter().all(u8::is_ascii_digit)
                        && matches!(w[6], b'"' | b':')
                    {
                        out.insert(String::from_utf8_lossy(&w[1..6]).into_owned());
                    }
                }
            }
        }
    }

    fn registered() -> BTreeSet<String> {
        let mut s: BTreeSet<String> = translated_codes_it()
            .iter()
            .map(|c| c.trim_start_matches("SLO-").to_string())
            .collect();
        for e in catalog::ENTRIES {
            s.insert(e.code.trim_start_matches("SLO-").to_string());
        }
        for c in SELF_DOCUMENTED {
            s.insert((*c).to_string());
        }
        s
    }

    #[test]
    fn every_used_code_is_registered_or_listed() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut used = BTreeSet::new();
        for ent in std::fs::read_dir(&crates).unwrap().flatten() {
            walk(&ent.path().join("src"), &mut used, false);
        }
        let reg = registered();
        let allow: BTreeSet<String> = NOT_YET_REGISTERED.iter().map(|s| s.to_string()).collect();
        let missing: Vec<_> = used
            .iter()
            .filter(|c| !reg.contains(*c) && !allow.contains(*c))
            .collect();
        assert!(
            missing.is_empty(),
            "codici usati ma non registrati: {missing:?}"
        );
    }

    #[test]
    fn registered_codes_are_removed_from_the_todo_list() {
        let reg = registered();
        let stale: Vec<_> = NOT_YET_REGISTERED
            .iter()
            .filter(|c| reg.contains(**c))
            .collect();
        assert!(
            stale.is_empty(),
            "da togliere da NOT_YET_REGISTERED: {stale:?}"
        );
    }

    /// Controllo inverso: ogni codice con traduzione o voce di catalogo deve essere emesso
    /// da codice di produzione (fuori da `i18n.rs`). Evita codici morti.
    #[test]
    fn every_registered_code_is_emitted_somewhere() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut emitted = BTreeSet::new();
        for ent in std::fs::read_dir(&crates).unwrap().flatten() {
            walk(&ent.path().join("src"), &mut emitted, true);
        }
        let dead: Vec<&str> = translated_codes_it()
            .iter()
            .copied()
            .chain(catalog::ENTRIES.iter().map(|e| e.code))
            .map(|c| c.trim_start_matches("SLO-"))
            .filter(|c| !emitted.contains(*c))
            .collect();
        assert!(dead.is_empty(), "codici registrati ma mai emessi: {dead:?}");
    }

    #[test]
    fn catalog_severity_matches_code_letter() {
        use crate::{Diagnostic, Severity, SourceFile};
        let f = SourceFile::new("a.sloth", "x");
        for e in catalog::ENTRIES {
            let bare = e.code.trim_start_matches("SLO-");
            let letter = bare.trim_start_matches("SLO-");
            let expected = match letter.as_bytes()[0] {
                b'E' => Severity::Error,
                b'W' | b'P' | b'D' => Severity::Warning,
                b'I' => Severity::Info,
                other => panic!("{}: lettera `{}` non valida", e.code, other as char),
            };
            assert_eq!(e.severity(), expected, "{}", e.code);
            let d = Diagnostic::new(bare, "m", f.span(0, 1));
            assert_eq!(
                d.severity,
                e.severity(),
                "{}: Diagnostic::new diverge",
                e.code
            );
        }
        assert_eq!(Severity::for_code("SLO-P0002"), Severity::Warning);
        assert_eq!(Severity::for_code("I9901"), Severity::Info);
    }

    #[test]
    fn catalog_entries_have_both_helps() {
        for e in catalog::ENTRIES {
            assert!(e.code.starts_with("SLO-"), "{}", e.code);
            assert!(!e.en_help.is_empty() && !e.it_help.is_empty(), "{}", e.code);
        }
    }
}

#[cfg(test)]
mod catalog_help_tests {
    use crate::{Diagnostic, Lang, SourceFile, i18n};

    #[test]
    fn new_fills_help_from_catalog_and_with_help_overrides() {
        let f = SourceFile::new("a.sloth", "x");
        let d = Diagnostic::new("E5311", "unknown argument", f.span(0, 1));
        assert!(d.help.contains("head:"), "{}", d.help);
        let o = Diagnostic::new("E5311", "m", f.span(0, 1)).with_help("custom");
        assert_eq!(o.help, "custom");
        let (_, it) = i18n::localize(&d, Lang::It);
        assert!(it.contains("sconosciuto"), "{it}");
        let (_, it2) = i18n::localize(&o, Lang::It);
        assert_eq!(it2, "custom");
        let u = Diagnostic::new("E9999", "m", f.span(0, 1));
        assert!(u.help.is_empty());
    }
}
