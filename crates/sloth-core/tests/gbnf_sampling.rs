// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! US-05: la grammatica GBNF emessa e' campionata 1.000 volte e ogni programma passa
//! per il front end; almeno il 99% non deve avere errori lessicali o sintattici.
//! Il campionatore legge il *testo* della grammatica (non le tabelle interne), cosi' un
//! disallineamento fra testo e parser fa fallire il test (AC-03).

use sloth_builtins::{REGISTRY, docs::modules};
use sloth_core::{check_source, grammar::gbnf};
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
enum Node {
    Lit(String),
    Class(Vec<char>),
    Rule(String),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    Opt(Box<Node>),
    Star(Box<Node>),
    Plus(Box<Node>),
}

struct P<'a> {
    c: Vec<char>,
    i: usize,
    _s: &'a str,
}

impl<'a> P<'a> {
    fn new(s: &'a str) -> Self {
        P {
            c: s.chars().collect(),
            i: 0,
            _s: s,
        }
    }
    fn ws(&mut self) {
        while self.i < self.c.len() && self.c[self.i] == ' ' {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }
    fn esc(&mut self) -> char {
        let ch = self.c[self.i];
        self.i += 1;
        if ch != '\\' {
            return ch;
        }
        let e = self.c[self.i];
        self.i += 1;
        match e {
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            o => o,
        }
    }
    fn alts(&mut self) -> Node {
        let mut v = vec![self.seq()];
        loop {
            self.ws();
            if self.peek() == Some('|') {
                self.i += 1;
                v.push(self.seq());
            } else {
                break;
            }
        }
        if v.len() == 1 {
            v.remove(0)
        } else {
            Node::Alt(v)
        }
    }
    fn seq(&mut self) -> Node {
        let mut v = Vec::new();
        loop {
            self.ws();
            match self.peek() {
                None | Some('|') | Some(')') => break,
                _ => v.push(self.term()),
            }
        }
        Node::Seq(v)
    }
    fn term(&mut self) -> Node {
        let a = self.atom();
        match self.peek() {
            Some('?') => {
                self.i += 1;
                Node::Opt(Box::new(a))
            }
            Some('*') => {
                self.i += 1;
                Node::Star(Box::new(a))
            }
            Some('+') => {
                self.i += 1;
                Node::Plus(Box::new(a))
            }
            _ => a,
        }
    }
    fn atom(&mut self) -> Node {
        match self.peek() {
            Some('"') => {
                self.i += 1;
                let mut s = String::new();
                while self.peek() != Some('"') {
                    s.push(self.esc());
                }
                self.i += 1;
                Node::Lit(s)
            }
            Some('[') => {
                self.i += 1;
                let mut set = Vec::new();
                while self.peek() != Some(']') {
                    let a = self.esc();
                    if self.peek() == Some('-') && self.c.get(self.i + 1) != Some(&']') {
                        self.i += 1;
                        let b = self.esc();
                        set.extend((a as u32..=b as u32).filter_map(char::from_u32));
                    } else {
                        set.push(a);
                    }
                }
                self.i += 1;
                Node::Class(set)
            }
            Some('(') => {
                self.i += 1;
                let n = self.alts();
                self.ws();
                assert_eq!(self.peek(), Some(')'));
                self.i += 1;
                n
            }
            _ => {
                let mut s = String::new();
                while let Some(ch) = self.peek() {
                    if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
                        s.push(ch);
                        self.i += 1;
                    } else {
                        break;
                    }
                }
                assert!(
                    !s.is_empty(),
                    "token inatteso a {}: {:?}",
                    self.i,
                    self.peek()
                );
                Node::Rule(s)
            }
        }
    }
}

fn parse_grammar(text: &str) -> BTreeMap<String, Node> {
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let (name, body) = l.split_once(" ::= ").expect("regola ben formata");
            (name.trim().to_string(), P::new(body).alts())
        })
        .collect()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn cost(n: &Node, costs: &BTreeMap<String, usize>) -> usize {
    match n {
        Node::Lit(s) => s.len(),
        Node::Class(_) => 1,
        Node::Rule(r) => costs.get(r).copied().unwrap_or(usize::MAX / 4),
        Node::Seq(v) => v
            .iter()
            .fold(0usize, |a, x| a.saturating_add(cost(x, costs))),
        Node::Alt(v) => v.iter().map(|x| cost(x, costs)).min().unwrap_or(0),
        Node::Opt(_) | Node::Star(_) => 0,
        Node::Plus(x) => cost(x, costs),
    }
}

fn min_costs(g: &BTreeMap<String, Node>) -> BTreeMap<String, usize> {
    let mut c: BTreeMap<String, usize> = BTreeMap::new();
    for _ in 0..200 {
        let mut changed = false;
        for (k, v) in g {
            let n = cost(v, &c);
            if c.get(k) != Some(&n) && n < c.get(k).copied().unwrap_or(usize::MAX) {
                c.insert(k.clone(), n);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    c
}

struct Sampler<'g> {
    g: &'g BTreeMap<String, Node>,
    costs: BTreeMap<String, usize>,
    rng: Rng,
}

impl Sampler<'_> {
    fn sample(&mut self, n: &Node, depth: usize, out: &mut String) {
        let deep = depth > 40 || out.len() > 6000;
        match n {
            Node::Lit(s) => out.push_str(s),
            Node::Class(set) => out.push(set[self.rng.below(set.len())]),
            Node::Rule(r) => {
                let body = self
                    .g
                    .get(r)
                    .unwrap_or_else(|| panic!("regola `{r}` non definita"))
                    .clone();
                self.sample(&body, depth + 1, out);
            }
            Node::Seq(v) => v.iter().for_each(|x| self.sample(x, depth, out)),
            Node::Alt(v) => {
                let i = if deep {
                    (0..v.len())
                        .min_by_key(|&i| cost(&v[i], &self.costs))
                        .unwrap_or(0)
                } else {
                    self.rng.below(v.len())
                };
                self.sample(&v[i], depth, out);
            }
            Node::Opt(x) => {
                if !deep && self.rng.below(2) == 0 {
                    self.sample(x, depth, out);
                }
            }
            Node::Star(x) => {
                let k = if deep { 0 } else { self.rng.below(3) };
                for _ in 0..k {
                    self.sample(x, depth, out);
                }
            }
            Node::Plus(x) => {
                let k = if deep { 1 } else { 1 + self.rng.below(2) };
                for _ in 0..k {
                    self.sample(x, depth, out);
                }
            }
        }
    }
}

fn grammar_text() -> String {
    let names: Vec<&str> = REGISTRY.iter().map(|s| s.name).collect();
    gbnf(&names, &modules())
}

fn is_syntax_error(code: &str) -> bool {
    let tail = code.rsplit('-').next().unwrap_or(code);
    tail.starts_with("E1") || tail.starts_with("E2")
}

#[test]
fn every_referenced_rule_is_defined_and_output_is_deterministic() {
    let text = grammar_text();
    assert_eq!(text, grammar_text());
    let g = parse_grammar(&text);
    fn refs(n: &Node, out: &mut Vec<String>) {
        match n {
            Node::Rule(r) => out.push(r.clone()),
            Node::Seq(v) | Node::Alt(v) => v.iter().for_each(|x| refs(x, out)),
            Node::Opt(x) | Node::Star(x) | Node::Plus(x) => refs(x, out),
            _ => {}
        }
    }
    let mut all = Vec::new();
    g.values().for_each(|n| refs(n, &mut all));
    for r in all {
        assert!(g.contains_key(&r), "regola `{r}` usata ma non definita");
    }
    assert!(g.contains_key("root"));
}

#[test]
fn committed_grammar_matches_the_generator() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/LLM/sloth.gbnf");
    if std::env::var_os("SLOTH_BLESS").is_some() {
        std::fs::write(path, grammar_text()).expect("scrittura grammatica");
    }
    let committed = std::fs::read_to_string(path).expect("docs/LLM/sloth.gbnf presente");
    assert_eq!(
        committed.trim_end(),
        grammar_text().trim_end(),
        "docs/LLM/sloth.gbnf e' disallineato dal parser: rigenera con `sloth docs --grammar gbnf > docs/LLM/sloth.gbnf`"
    );
}

#[test]
fn one_thousand_sampled_programs_are_99_percent_syntactically_valid() {
    let text = grammar_text();
    let g = parse_grammar(&text);
    let costs = min_costs(&g);
    let root = g.get("root").expect("root").clone();
    let mut s = Sampler {
        g: &g,
        costs,
        rng: Rng(0x9E37_79B9_7F4A_7C15),
    };
    let total = 1000;
    let mut bad = Vec::new();
    let mut tally: BTreeMap<String, usize> = BTreeMap::new();
    for k in 0..total {
        let mut src = String::new();
        s.sample(&root, 0, &mut src);
        let out = check_source(&format!("s{k}.sloth"), &src, false, false);
        if out
            .report
            .diagnostics
            .iter()
            .any(|d| is_syntax_error(&d.code))
        {
            for d in out
                .report
                .diagnostics
                .iter()
                .filter(|d| is_syntax_error(&d.code))
            {
                *tally
                    .entry(format!("{} {}", d.code, d.message))
                    .or_default() += 1;
            }
            bad.push(src);
        }
    }
    let ok = total - bad.len();
    let pct = ok as f64 * 100.0 / total as f64;
    eprintln!("GBNF_VALID_PCT={pct:.1}");
    let mut t: Vec<_> = tally.into_iter().collect();
    t.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (m, n) in t.iter().take(12) {
        eprintln!("TALLY {n} {m}");
    }
    if pct < 99.0 {
        for b in bad.iter().filter(|b| b.len() < 400).take(3) {
            eprintln!("--- non valido ---\n{b}");
        }
    }
    assert!(pct >= 99.0, "validita' {pct:.1}% < 99%");
}
