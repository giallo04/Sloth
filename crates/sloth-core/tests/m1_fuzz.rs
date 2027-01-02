// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M1 US-08: fuzzer deterministico degli alberi di operazioni (primitive, booleane,
//! trasformazioni, deformazioni, `lattice`, campi) con riduzione dei casi difettosi.
//!
//! Ogni albero `i` nasce da un PRNG SplitMix64 inizializzato con `SEED ^ i`: l'esito non dipende
//! dal numero di thread. Un albero è *difettoso* se la build produce un errore di chiusura
//! (`SLO-E9901..E9905`, o `SLO-E6105` del kernel) oppure va in panico. Il caso difettoso viene
//! ridotto al minimo e salvato in `tests/regressions/open_mesh/fuzz_<seed>_<indice>.sloth`.
//!
//! I difetti già noti (bug aperti del kernel) stanno in `tests/regressions/open_mesh/fuzz_known.txt`
//! come righe `<seed> <indice> <codici>`: il test fallisce solo per difetti nuovi, e li salva ridotti.
//!
//! Variabili d'ambiente: `SLOTH_FUZZ_TREES` (numero di alberi), `SLOTH_FUZZ_SEED`,
//! `SLOTH_FUZZ_START` (indice del primo albero, per eseguire a tranche).

use sloth_core::dfam::DfamConfig;
use sloth_core::{BuildOptions, build_source};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

const DEFAULT_SEED: u64 = 0x5107_0001;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    /// Lunghezza in mm con un decimale, in `[lo, hi]`.
    fn len(&mut self, lo: i64, hi: i64) -> f64 {
        (lo * 10 + self.below((hi - lo) as u64 * 10 + 1) as i64) as f64 / 10.0
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Box(f64, f64, f64),
    Cyl(f64, f64),
    Sph(f64),
    Union(Box<Node>, Box<Node>),
    Diff(Box<Node>, Box<Node>),
    Inter(Box<Node>, Box<Node>),
    Move(Box<Node>, f64, f64, f64),
    Rot(Box<Node>, f64),
    Twist(Box<Node>, f64, f64),
    Taper(Box<Node>, f64, f64),
    Bend(Box<Node>, f64, f64),
    /// `lattice` su una primitiva: (foglia, periodo, spessore).
    Lattice(Box<Node>, f64, f64),
    /// Due sfere-campo unite in modo morbido e riconvertite: (r1, r2, dx, k).
    FieldBlob(f64, f64, f64, f64),
}

fn leaf(r: &mut Rng) -> Node {
    match r.below(3) {
        0 => Node::Box(r.len(4, 20), r.len(4, 20), r.len(4, 20)),
        1 => Node::Cyl(r.len(2, 10), r.len(4, 20)),
        _ => Node::Sph(r.len(3, 10)),
    }
}

fn gen_tree(r: &mut Rng, depth: u32) -> Node {
    if depth == 0 {
        return leaf(r);
    }
    let a = |r: &mut Rng| Box::new(gen_tree(r, depth - 1));
    match r.below(100) {
        0..=14 => leaf(r),
        15..=34 => Node::Union(a(r), a(r)),
        35..=52 => Node::Diff(a(r), a(r)),
        53..=62 => Node::Inter(a(r), a(r)),
        63..=76 => {
            let c = a(r);
            Node::Move(c, r.len(-8, 8), r.len(-8, 8), r.len(-8, 8))
        }
        77..=82 => {
            let c = a(r);
            Node::Rot(c, r.len(5, 85))
        }
        83..=86 => {
            let c = a(r);
            Node::Twist(c, r.len(10, 90), r.len(10, 30))
        }
        87..=90 => {
            let c = a(r);
            Node::Taper(c, r.len(3, 9) / 10.0, r.len(10, 30))
        }
        91..=93 => {
            let c = a(r);
            Node::Bend(c, r.len(10, 60), r.len(10, 40))
        }
        94..=96 => Node::Lattice(Box::new(leaf(r)), r.len(5, 9), r.len(1, 2)),
        _ => Node::FieldBlob(r.len(4, 8), r.len(3, 6), r.len(3, 8), r.len(1, 3)),
    }
}

fn expr(n: &Node) -> String {
    match n {
        Node::Box(x, y, z) => format!("box([{x}mm, {y}mm, {z}mm])"),
        Node::Cyl(r, h) => format!("cylinder(r: {r}mm, h: {h}mm)"),
        Node::Sph(r) => format!("sphere(r: {r}mm)"),
        Node::Union(a, b) => format!("({} + {})", expr(a), expr(b)),
        Node::Diff(a, b) => format!("({} - {})", expr(a), expr(b)),
        Node::Inter(a, b) => format!("intersection([{}, {}])", expr(a), expr(b)),
        Node::Move(a, x, y, z) => format!("({}).move([{x}mm, {y}mm, {z}mm])", expr(a)),
        Node::Rot(a, d) => format!("({}).rot(z: {d}deg)", expr(a)),
        Node::Twist(a, d, o) => format!(
            "twist({}, angle: {d}deg, over: {o}mm, quality: \"draft\")",
            expr(a)
        ),
        Node::Taper(a, s, o) => format!(
            "taper({}, scale_end: {s}, over: {o}mm, quality: \"draft\")",
            expr(a)
        ),
        Node::Bend(a, d, o) => format!(
            "bend({}, angle: {d}deg, over: {o}mm, quality: \"draft\")",
            expr(a)
        ),
        Node::Lattice(a, p, t) => format!(
            "lattice({}, period: {p}mm, thickness: {t}mm, quality: \"draft\")",
            expr(a)
        ),
        Node::FieldBlob(r1, r2, dx, k) => format!(
            "field_to_solid(smooth_union(field_sphere(r: {r1}mm), field_sphere(r: {r2}mm).move(by: [{dx}mm, 0mm, 0mm]), k: {k}mm), quality: \"draft\")"
        ),
    }
}

fn source(n: &Node) -> String {
    format!("sloth 2.0;\npart Fuzz() {{\n    {}\n}}\n", expr(n))
}

fn tree(seed: u64, index: u64) -> Node {
    let mut r = Rng(seed ^ index.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let depth = 1 + r.below(4) as u32;
    gen_tree(&mut r, depth)
}

/// Esito di una build.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// Nessun problema di chiusura (compresi i modelli rifiutati per altri errori).
    Fine,
    /// Il kernel ha rifiutato il risultato (`SLO-E6105`): errore esplicito, nessun file esce.
    Refused,
    /// Una mesh difettosa è arrivata al cancello (`SLO-E9901..E9905`) o la build è andata in panico.
    Defective(Vec<String>),
}

fn defect(n: &Node) -> Option<Vec<String>> {
    match outcome(n) {
        Outcome::Defective(c) => Some(c),
        _ => None,
    }
}

fn outcome(n: &Node) -> Outcome {
    let src = source(n);
    let mut dfam = DfamConfig::default();
    dfam.set_lenient(true); // sospensione, sbalzi e simili non riguardano la chiusura
    let opts = BuildOptions {
        allow_open_mesh: false,
        dfam,
        ..BuildOptions::default()
    };
    let res = catch_unwind(AssertUnwindSafe(|| build_source("fuzz.sloth", &src, &opts)));
    let Ok(out) = res else {
        return Outcome::Defective(vec!["PANIC".to_string()]);
    };
    let codes: Vec<String> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .map(|d| d.code.clone())
        .filter(|c| {
            matches!(
                c.as_str(),
                "SLO-E9901" | "SLO-E9902" | "SLO-E9903" | "SLO-E9904" | "SLO-E9905"
            )
        })
        .collect();
    if !codes.is_empty() {
        Outcome::Defective(codes)
    } else if out
        .diagnostic_report
        .diagnostics
        .iter()
        .any(|d| d.code == "SLO-E6105")
    {
        Outcome::Refused
    } else {
        Outcome::Fine
    }
}

/// Tutte le riduzioni di un passo: sostituire un nodo con un suo figlio, o semplificare una foglia.
fn reductions(n: &Node) -> Vec<Node> {
    let mut out = Vec::new();
    match n {
        Node::Box(x, y, z) => {
            for (a, b, c) in [(x / 2.0, *y, *z), (*x, y / 2.0, *z), (*x, *y, z / 2.0)] {
                if a >= 1.0 && b >= 1.0 && c >= 1.0 {
                    out.push(Node::Box(
                        a.round().max(1.0),
                        b.round().max(1.0),
                        c.round().max(1.0),
                    ));
                }
            }
        }
        Node::Cyl(r, h) => {
            if *r > 1.0 {
                out.push(Node::Cyl((r / 2.0).round().max(1.0), *h));
            }
            if *h > 1.0 {
                out.push(Node::Cyl(*r, (h / 2.0).round().max(1.0)));
            }
        }
        Node::Sph(r) => {
            if *r > 1.0 {
                out.push(Node::Sph((r / 2.0).round().max(1.0)));
            }
        }
        Node::Union(a, b) | Node::Diff(a, b) | Node::Inter(a, b) => {
            out.push((**a).clone());
            out.push((**b).clone());
            let rebuild = |a: Node, b: Node| match n {
                Node::Union(..) => Node::Union(Box::new(a), Box::new(b)),
                Node::Diff(..) => Node::Diff(Box::new(a), Box::new(b)),
                _ => Node::Inter(Box::new(a), Box::new(b)),
            };
            for r in reductions(a) {
                out.push(rebuild(r, (**b).clone()));
            }
            for r in reductions(b) {
                out.push(rebuild((**a).clone(), r));
            }
        }
        Node::Move(a, x, y, z) => {
            out.push((**a).clone());
            for r in reductions(a) {
                out.push(Node::Move(Box::new(r), *x, *y, *z));
            }
            if (*x, *y, *z) != (0.0, 0.0, 0.0) {
                out.push(Node::Move(
                    a.clone(),
                    x.round() / 2.0,
                    y.round() / 2.0,
                    z.round() / 2.0,
                ));
            }
        }
        Node::Rot(a, d) => {
            out.push((**a).clone());
            for r in reductions(a) {
                out.push(Node::Rot(Box::new(r), *d));
            }
        }
        Node::Twist(a, d, o) => {
            out.push((**a).clone());
            for r in reductions(a) {
                out.push(Node::Twist(Box::new(r), *d, *o));
            }
        }
        Node::Taper(a, s, o) => {
            out.push((**a).clone());
            for r in reductions(a) {
                out.push(Node::Taper(Box::new(r), *s, *o));
            }
        }
        Node::Bend(a, d, o) => {
            out.push((**a).clone());
            for r in reductions(a) {
                out.push(Node::Bend(Box::new(r), *d, *o));
            }
        }
        Node::Lattice(a, p, t) => {
            out.push((**a).clone());
            for r in reductions(a) {
                out.push(Node::Lattice(Box::new(r), *p, *t));
            }
        }
        Node::FieldBlob(r1, ..) => out.push(Node::Sph(*r1)),
    }
    out
}

/// Somma dei parametri numerici: serve a far progredire lo shrinker anche a parità di struttura.
fn mag(n: &Node) -> f64 {
    match n {
        Node::Box(x, y, z) => x + y + z,
        Node::Cyl(r, h) => r + h,
        Node::Sph(r) => *r,
        Node::Union(a, b) | Node::Diff(a, b) | Node::Inter(a, b) => mag(a) + mag(b),
        Node::Move(a, x, y, z) => mag(a) + x.abs() + y.abs() + z.abs(),
        Node::Rot(a, d) => mag(a) + d,
        Node::Twist(a, d, o) | Node::Bend(a, d, o) => mag(a) + d + o,
        Node::Taper(a, s, o) => mag(a) + s + o,
        Node::Lattice(a, p, t) => mag(a) + p + t,
        Node::FieldBlob(a, b, c, d) => a + b + c + d,
    }
}

fn size(n: &Node) -> usize {
    match n {
        Node::Union(a, b) | Node::Diff(a, b) | Node::Inter(a, b) => 1 + size(a) + size(b),
        Node::Move(a, ..)
        | Node::Rot(a, ..)
        | Node::Twist(a, ..)
        | Node::Taper(a, ..)
        | Node::Bend(a, ..)
        | Node::Lattice(a, ..) => 1 + size(a),
        _ => 1,
    }
}

/// Riduce `n` finché `bad` resta vero: accetta la prima riduzione che mantiene il difetto.
fn shrink(mut n: Node, bad: &dyn Fn(&Node) -> bool) -> Node {
    for _ in 0..300 {
        let before = (size(&n), mag(&n));
        let mut progressed = false;
        for cand in reductions(&n) {
            let key = (size(&cand), mag(&cand));
            if (key.0 < before.0 || (key.0 == before.0 && key.1 < before.1)) && bad(&cand) {
                n = cand;
                progressed = true;
                break;
            }
        }
        if !progressed {
            break;
        }
    }
    n
}

fn regressions_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/regressions/open_mesh")
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| {
            let v = v.trim();
            v.strip_prefix("0x")
                .map(|h| u64::from_str_radix(h, 16).ok())
                .unwrap_or_else(|| v.parse().ok())
        })
        .unwrap_or(default)
}

fn run_fuzz(default_trees: u64) {
    let trees = env_u64("SLOTH_FUZZ_TREES", default_trees);
    let seed = env_u64("SLOTH_FUZZ_SEED", DEFAULT_SEED);
    // Indice del primo albero: permette di eseguire un grande numero di alberi a tranche.
    let start = env_u64("SLOTH_FUZZ_START", 0);
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(8) as u64;
    let mut found: Vec<(u64, Vec<String>)> = Vec::new();
    let mut refused_total = 0u64;
    std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|w| {
                // Stack ampio: il compilatore ricorre in profondita' su espressioni annidate.
                std::thread::Builder::new()
                    .stack_size(64 << 20)
                    .spawn_scoped(s, move || {
                        let mut bad = Vec::new();
                        let mut refused = 0u64;
                        let mut i = start + w;
                        while i < start + trees {
                            match outcome(&tree(seed, i)) {
                                Outcome::Defective(codes) => bad.push((i, codes)),
                                Outcome::Refused => refused += 1,
                                Outcome::Fine => {}
                            }
                            i += workers;
                        }
                        (bad, refused)
                    })
                    .expect("avvio del thread")
            })
            .collect();
        for h in handles {
            let (bad, refused) = h.join().expect("thread del fuzzer");
            found.extend(bad);
            refused_total += refused;
        }
    });
    found.sort();
    let known = known_defects();
    let new: Vec<&(u64, Vec<String>)> = found
        .iter()
        .filter(|(i, _)| !known.contains(&(seed, *i)))
        .collect();
    eprintln!(
        "fuzz: seed=0x{seed:x} alberi={trees} difettosi={} (noti={}, nuovi={}) rifiutati_dal_kernel={refused_total} thread={workers}",
        found.len(),
        found.len() - new.len(),
        new.len()
    );
    for (i, codes) in &found {
        eprintln!("fuzz-defect 0x{seed:x} {i} {}", codes.join(","));
    }
    if std::env::var("SLOTH_FUZZ_LIST_ONLY").is_ok() {
        return; // modalita' di raccolta: elenca i difetti senza ridurre ne' salvare
    }
    if let Some((index, codes)) = new.first() {
        let original = tree(seed, *index);
        let minimal = shrink(original.clone(), &|c| defect(c).is_some());
        let name = format!("fuzz_{seed:x}_{index}.sloth");
        let path = regressions_dir().join(&name);
        let header = format!(
            "// Trovato dal fuzzer (M1 US-08): seed 0x{seed:x}, albero {index}, codici {codes:?}.\n// Ridotto da {} a {} nodi.\n",
            size(&original),
            size(&minimal)
        );
        let _ = std::fs::create_dir_all(regressions_dir());
        std::fs::write(&path, format!("{header}{}", source(&minimal))).expect("salva il caso");
        panic!(
            "il fuzzer ha trovato {} difetti NUOVI su {trees} alberi; primo: indice {index} {codes:?}, ridotto e salvato in tests/regressions/open_mesh/{name}",
            new.len()
        );
    }
}

/// Difetti noti: `(seed, indice)` letti da `fuzz_known.txt` (righe `0x<seed> <indice> <codici>`).
fn known_defects() -> std::collections::BTreeSet<(u64, u64)> {
    let text =
        std::fs::read_to_string(regressions_dir().join("fuzz_known.txt")).unwrap_or_default();
    text.lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let seed = it.next()?.trim_start_matches("0x");
            Some((
                u64::from_str_radix(seed, 16).ok()?,
                it.next()?.parse().ok()?,
            ))
        })
        .collect()
}

#[test]
fn m1_us08_ac02_fuzz_ten_thousand_trees_stay_closed() {
    run_fuzz(10_000);
}

#[test]
#[ignore = "100.000 alberi: lento, si lancia a mano o in CI notturna"]
fn m1_us08_ac02_fuzz_hundred_thousand_trees_stay_closed() {
    run_fuzz(100_000);
}

#[test]
fn m1_us08_ac02_generator_is_deterministic_and_varied() {
    let a: Vec<String> = (0..50).map(|i| source(&tree(DEFAULT_SEED, i))).collect();
    let b: Vec<String> = (0..50).map(|i| source(&tree(DEFAULT_SEED, i))).collect();
    assert_eq!(a, b);
    let distinct: std::collections::BTreeSet<_> = a.iter().collect();
    assert!(distinct.len() > 40, "alberi poco vari: {}", distinct.len());
    let all = a.join("\n");
    for needle in [
        "union",
        " + ",
        " - ",
        "intersection",
        ".move",
        "twist",
        "lattice",
    ] {
        let many: String = (0..2000)
            .map(|i| source(&tree(DEFAULT_SEED, i)))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            many.contains(needle) || all.contains(needle),
            "manca {needle}"
        );
    }
}

#[test]
fn m1_us08_ac03_shrinker_minimises_a_synthetic_defect() {
    // Difetto sintetico: "contiene una sfera di raggio > 4".
    fn has_big_sphere(n: &Node) -> bool {
        match n {
            Node::Sph(r) => *r > 4.0,
            Node::Union(a, b) | Node::Diff(a, b) | Node::Inter(a, b) => {
                has_big_sphere(a) || has_big_sphere(b)
            }
            Node::Move(a, ..)
            | Node::Rot(a, ..)
            | Node::Twist(a, ..)
            | Node::Taper(a, ..)
            | Node::Bend(a, ..)
            | Node::Lattice(a, ..) => has_big_sphere(a),
            _ => false,
        }
    }
    let big = Node::Union(
        Box::new(Node::Move(
            Box::new(Node::Box(10.0, 8.0, 6.0)),
            1.0,
            2.0,
            3.0,
        )),
        Box::new(Node::Diff(
            Box::new(Node::Twist(Box::new(Node::Sph(9.0)), 30.0, 20.0)),
            Box::new(Node::Cyl(3.0, 10.0)),
        )),
    );
    assert!(has_big_sphere(&big));
    let min = shrink(big, &has_big_sphere);
    assert_eq!(min, Node::Sph(5.0), "{min:?}");
}
