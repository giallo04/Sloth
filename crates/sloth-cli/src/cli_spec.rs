// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Definizione unica dei sottocomandi di `sloth` (M0 US-04).
//!
//! `sloth --help` e `sloth <cmd> --help` sono generati da `COMMANDS`; il test
//! `m62_help` verifica che la tabella, il parsing e `docs/cli.md` restino allineati.
//! Il modulo non dipende dal resto del crate, cosi' i test d'integrazione lo includono.

/// Un'opzione di un sottocomando: `flags` come mostrato nell'aiuto, es. `-o, --out <dir>`.
pub struct OptionDef {
    pub flags: &'static str,
    pub help: &'static str,
}

/// Un sottocomando.
pub struct CommandDef {
    pub name: &'static str,
    /// Riga completa mostrata sotto `USAGE:` di `sloth --help`.
    pub synopsis: &'static str,
    /// Prima riga di `sloth <cmd> --help`.
    pub usage: &'static str,
    pub about: &'static str,
    pub options_title: Option<&'static str>,
    pub options: &'static [OptionDef],
}

impl CommandDef {
    /// Flag lunghi (`--xxx`) dichiarati dal comando (usato dai test `m62_help`).
    #[allow(dead_code)]
    pub fn long_flags(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.options.iter().flat_map(|o| {
            o.flags
                .split(|c: char| c == ',' || c.is_whitespace())
                .filter(|t| t.starts_with("--"))
        })
    }
}

pub const COMMANDS: &[CommandDef] = &[
    CommandDef {
        name: "build",
        synopsis: "sloth build <file.sloth> [--set k=v]... [--limit k=v]... [--jobs <N>] [--kernel auto|manifold] [--only Name,...] [--out <dir>] [--format text|json] [--lang en|it] [--deny-warnings] [--dfam P0008=warning]... [--lenient] [--allow-open-mesh] [--export stl,3mf,obj,ply,glb,png]",
        usage: "sloth build <file.sloth> [options]",
        about: "Compila le parti del file ed esporta STL.",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "-o, --out <dir>",
                help: "cartella di output (default: out)",
            },
            OptionDef {
                flags: "--set NAME=VALUE",
                help: "sovrascrive un `param`",
            },
            OptionDef {
                flags: "--limit NAME=VALUE",
                help: "sovrascrive un limite (max_steps, max_triangles, max_cells, ...)",
            },
            OptionDef {
                flags: "-j, --jobs <n>",
                help: "numero di worker",
            },
            OptionDef {
                flags: "--export <formati>",
                help: "stl, 3mf, obj, ply, glb, png",
            },
            OptionDef {
                flags: "--only <A,B>",
                help: "compila solo queste parti",
            },
            OptionDef {
                flags: "--kernel <k>",
                help: "auto|manifold",
            },
            OptionDef {
                flags: "--format <f>",
                help: "text|json",
            },
            OptionDef {
                flags: "--lang <l>",
                help: "en|it",
            },
            OptionDef {
                flags: "--dfam <CODICE=livello>",
                help: "severita' di una regola DFAM",
            },
            OptionDef {
                flags: "--lenient",
                help: "export permissivo",
            },
            OptionDef {
                flags: "--allow-open-mesh",
                help: "esporta anche mesh non chiuse",
            },
            OptionDef {
                flags: "--stats",
                help: "tempi per fase e picco triangoli su stderr",
            },
            OptionDef {
                flags: "--deny-warnings",
                help: "i warning diventano errori",
            },
            OptionDef {
                flags: "--dry-run",
                help: "solo stima (come `sloth estimate`)",
            },
        ],
    },
    CommandDef {
        name: "check",
        synopsis: "sloth check <file.sloth> [--fix] [--expand] [--stats] [--format text|json] [--lang en|it] [--deny-warnings]",
        usage: "sloth check <file.sloth> [options]",
        about: "Controlla il file senza costruire la geometria.",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "--fix",
                help: "applica le correzioni automatiche",
            },
            OptionDef {
                flags: "--expand",
                help: "stampa la forma lunga dopo le riscritture 2.0",
            },
            OptionDef {
                flags: "--stats",
                help: "token lessicali e BPE del file (su stderr)",
            },
            OptionDef {
                flags: "--deny-warnings",
                help: "i warning diventano errori",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato dei diagnostici",
            },
            OptionDef {
                flags: "--lang en|it",
                help: "lingua dei messaggi",
            },
        ],
    },
    CommandDef {
        name: "estimate",
        synopsis: "sloth estimate <file.sloth> [--set N=V] [--limit N=V]   (stima celle/triangoli, = build --dry-run)",
        usage: "sloth estimate <file.sloth> [options]",
        about: "Stima bbox, celle e triangoli di ogni `field_to_solid` senza meshing\ne segnala i campi oltre `max_cells` (E5330).",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "--set NAME=VALUE",
                help: "sovrascrive un `param`",
            },
            OptionDef {
                flags: "--limit NAME=VALUE",
                help: "sovrascrive un limite",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato dei diagnostici (default: SLOTH_FORMAT)",
            },
            OptionDef {
                flags: "--lang en|it",
                help: "lingua dei messaggi",
            },
        ],
    },
    CommandDef {
        name: "preview",
        synopsis: "sloth preview <file.sloth> [--part A,B] [--view iso,front,back,left,right,top,bottom] [--cutaway x|y|z=<mm>] [--zoom <f>] [--size <px>] [--turntable <N>] [--set k=v]... [--out <dir>]",
        usage: "sloth preview <file.sloth> [options]",
        about: "Rende un'anteprima PNG deterministica di ogni parte (o piatto) senza scrivere STL.",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "--part A,B",
                help: "solo queste parti",
            },
            OptionDef {
                flags: "--view <lista>",
                help: "viste: iso, front, back, left, right, top, bottom (default: iso,front,top,right)",
            },
            OptionDef {
                flags: "--cutaway x|y|z=<mm>",
                help: "sezione: tiene il lato <= quota",
            },
            OptionDef {
                flags: "--zoom <f>",
                help: "ingrandimento (default 1)",
            },
            OptionDef {
                flags: "--size <px>",
                help: "lato di ogni cella (default 400, 16..2048)",
            },
            OptionDef {
                flags: "--turntable <N>",
                help: "N fotogrammi di una rotazione completa invece della griglia",
            },
            OptionDef {
                flags: "--smooth <gradi>",
                help: "soglia normali lisce (default 40, 0 = piatto)",
            },
            OptionDef {
                flags: "--no-legend",
                help: "niente legenda colori",
            },
            OptionDef {
                flags: "--set NAME=VALUE",
                help: "sovrascrive un `param`",
            },
            OptionDef {
                flags: "-o, --out <dir>",
                help: "cartella di output (default: out)",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato dei diagnostici (default: SLOTH_FORMAT)",
            },
            OptionDef {
                flags: "--lang en|it",
                help: "lingua dei messaggi",
            },
        ],
    },
    CommandDef {
        name: "inspect",
        synopsis: "sloth inspect <file.sloth> [--part A,B] [--contacts] [--set k=v]... [--format text|json] [--lang en|it]",
        usage: "sloth inspect <file.sloth> [options]",
        about: "Ispeziona volume, ingombro, componenti, spessore minimo e contatti delle parti.",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "--part A,B",
                help: "ispeziona solo queste parti",
            },
            OptionDef {
                flags: "--contacts",
                help: "stima i contatti/giochi tra le parti",
            },
            OptionDef {
                flags: "--set NAME=VALUE",
                help: "sovrascrive un `param`",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato di uscita (default: SLOTH_FORMAT)",
            },
            OptionDef {
                flags: "--lang en|it",
                help: "lingua dei messaggi",
            },
        ],
    },
    CommandDef {
        name: "fmt",
        synopsis: "sloth fmt <file.sloth> [--check] [--migrate] [--compact] [--lang en|it]",
        usage: "sloth fmt <file.sloth>",
        about: "Formatta il sorgente.",
        options_title: None,
        options: &[
            OptionDef {
                flags: "--check",
                help: "esce con 1 se il file non e' formattato",
            },
            OptionDef {
                flags: "--migrate",
                help: "porta a `sloth 2.0;` e toglie i suffissi mm/deg ridondanti",
            },
            OptionDef {
                flags: "--compact",
                help: "con --migrate: toglie le unita' ridondanti anche dai file 2.0",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato dei diagnostici (default: SLOTH_FORMAT)",
            },
            OptionDef {
                flags: "--lang en|it",
                help: "lingua dei messaggi",
            },
        ],
    },
    CommandDef {
        name: "idioms",
        synopsis: "sloth idioms <dir> [--top <N>] [--format text|json]",
        usage: "sloth idioms <dir> [options]",
        about: "Cerca le chiamate clonate nei file .sloth e le ordina per token x occorrenze.",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "--top <N>",
                help: "quante forme mostrare (default 20)",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato dell'uscita",
            },
        ],
    },
    CommandDef {
        name: "tokens",
        synopsis: "sloth tokens <file.sloth|dir>... [--items] [--top <N>] [--format text|json]   (costo in token lessicali e BPE)",
        usage: "sloth tokens <file.sloth|dir>... [options]",
        about: "Conta i token lessicali (identificatori, numeri, stringhe, punteggiatura; commenti esclusi),\ncon la stessa regola di scripts/measure_baseline.py. Le cartelle sono lette ricorsivamente.",
        options_title: Some("Opzioni:"),
        options: &[
            OptionDef {
                flags: "--items",
                help: "dettaglio per elemento di primo livello (fn, part, let, ...)",
            },
            OptionDef {
                flags: "--top <N>",
                help: "con --items, solo i N elementi piu' costosi per file",
            },
            OptionDef {
                flags: "--format text|json",
                help: "formato di uscita (default: SLOTH_FORMAT)",
            },
        ],
    },
    CommandDef {
        name: "schema",
        synopsis: "sloth schema [diagnostic|report]",
        usage: "sloth schema",
        about: "Stampa lo schema JSON dei report.",
        options_title: None,
        options: &[],
    },
    CommandDef {
        name: "builtins",
        synopsis: "sloth builtins [--json]",
        usage: "sloth builtins [--json]",
        about: "Elenca i builtin registrati.",
        options_title: None,
        options: &[OptionDef {
            flags: "--json",
            help: "uscita JSON",
        }],
    },
    CommandDef {
        name: "docs",
        synopsis: "sloth docs [--topic <module>] [--format md|json] [--bundle min|full] [--card] [--grammar gbnf]",
        usage: "sloth docs [opzioni]",
        about: "Mostra la documentazione dei builtin, la Language Card (`--card`) e la grammatica (`--grammar gbnf`).",
        options_title: None,
        options: &[
            OptionDef {
                flags: "--topic <modulo>",
                help: "filtra per modulo",
            },
            OptionDef {
                flags: "--format md|json",
                help: "formato di uscita",
            },
            OptionDef {
                flags: "--bundle min|full",
                help: "guida completa per LLM",
            },
            OptionDef {
                flags: "--card",
                help: "Language Card 2.0 compatta",
            },
            OptionDef {
                flags: "--grammar gbnf",
                help: "grammatica GBNF per generazione vincolata",
            },
        ],
    },
    CommandDef {
        name: "calibrate",
        synopsis: "sloth calibrate [--printer <id>] [--out <file.sloth>]   (genera un file di calibrazione: fori, perni, ponti, sbalzi)",
        usage: "sloth calibrate [--printer <id>] [--out <file.sloth>]",
        about: "Genera un file .sloth di calibrazione (fori, perni, ponti, sbalzi).",
        options_title: None,
        options: &[
            OptionDef {
                flags: "--printer <id>",
                help: "profilo della stampante",
            },
            OptionDef {
                flags: "--out <file.sloth>",
                help: "file di uscita",
            },
        ],
    },
    CommandDef {
        name: "serve",
        synopsis: "sloth serve [<file.sloth>] [options]   (avvia lo studio web locale `sloth-serve`)",
        usage: "sloth serve [<file.sloth>] [options]",
        about: "Avvia lo studio web locale (`sloth-serve`) con gli stessi argomenti.",
        options_title: None,
        options: &[],
    },
    CommandDef {
        name: "version",
        synopsis: "sloth version",
        usage: "sloth version",
        about: "Stampa versione e backend geometrico.",
        options_title: None,
        options: &[],
    },
];

pub fn find(name: &str) -> Option<&'static CommandDef> {
    COMMANDS.iter().find(|c| c.name == name)
}

/// Testo di `sloth <cmd> --help`.
pub fn render_help(name: &str) -> Option<String> {
    let c = find(name)?;
    let mut s = format!("{}\n\n{}\n\n", c.usage, c.about);
    if let Some(t) = c.options_title {
        s.push_str(t);
        s.push('\n');
    }
    for o in c.options {
        s.push_str(&format!("  {:<22} {}\n", o.flags, o.help));
    }
    s.push_str(&format!(
        "  {:<22} {}\n",
        "-h, --help", "mostra questo aiuto"
    ));
    Some(s)
}

/// Righe di `USAGE:` per `sloth --help`.
pub fn usage_lines() -> String {
    COMMANDS
        .iter()
        .map(|c| format!("    {}\n", c.synopsis))
        .collect()
}
