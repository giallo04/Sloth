// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Conteggio BPE `o200k_base` (D-32), senza dipendenze.
//!
//! Riproduce `bpe_count` di `scripts/measure_baseline.py`: vocabolario versionato in
//! `scripts/tokenizer/` (incluso nel binario), stessa pulizia del sorgente e stessa
//! divisione in pezzi. Le classi Unicode `\p{..}` sono approssimate con quelle di `char`:
//! coincide per ASCII e lettere latine.

use std::collections::HashMap;
use std::sync::OnceLock;

const VOCAB_GZ: &[u8] = include_bytes!("../../../scripts/tokenizer/o200k_base.tiktoken.gz");

// ---- DEFLATE (RFC 1951) ----

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    len: u32,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        while self.len < n {
            self.buf |= u32::from(*self.data.get(self.pos)?) << self.len;
            self.pos += 1;
            self.len += 8;
        }
        let v = self.buf & ((1u32 << n) - 1);
        self.buf >>= n;
        self.len -= n;
        Some(v)
    }
}

/// Codice di Huffman canonico: numero di codici per lunghezza e simboli in ordine.
struct Huffman {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Self {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + count[i - 1];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Huffman { count, symbol }
    }

    fn decode(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for &n in &self.count[1..] {
            code |= bits.take(1)? as i32;
            let count = i32::from(n);
            if code - first < count {
                return self.symbol.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

fn codes(bits: &mut Bits, lit: &Huffman, dist: &Huffman, out: &mut Vec<u8>) -> Option<()> {
    loop {
        let sym = lit.decode(bits)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Some(()),
            _ => {
                let i = usize::from(sym - 257);
                let len = usize::from(*LEN_BASE.get(i)?)
                    + bits.take(u32::from(LEN_EXTRA[i]))? as usize;
                let d = usize::from(dist.decode(bits)?);
                let back = usize::from(*DIST_BASE.get(d)?)
                    + bits.take(u32::from(DIST_EXTRA[d]))? as usize;
                let from = out.len().checked_sub(back)?;
                for k in 0..len {
                    let b = out[from + k];
                    out.push(b);
                }
            }
        }
    }
}

fn dynamic_tables(bits: &mut Bits) -> Option<(Huffman, Huffman)> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let nlit = bits.take(5)? as usize + 257;
    let ndist = bits.take(5)? as usize + 1;
    let ncode = bits.take(4)? as usize + 4;
    let mut cl = [0u8; 19];
    for &i in ORDER.iter().take(ncode) {
        cl[i] = bits.take(3)? as u8;
    }
    let clh = Huffman::new(&cl);
    let mut lengths = Vec::with_capacity(nlit + ndist);
    while lengths.len() < nlit + ndist {
        let sym = clh.decode(bits)?;
        let (value, repeat) = match sym {
            0..=15 => (sym as u8, 1),
            16 => (*lengths.last()?, 3 + bits.take(2)?),
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths.extend(std::iter::repeat_n(value, repeat as usize));
    }
    Some((
        Huffman::new(&lengths[..nlit]),
        Huffman::new(&lengths[nlit..]),
    ))
}

fn inflate(data: &[u8]) -> Option<Vec<u8>> {
    let mut bits = Bits {
        data,
        pos: 0,
        buf: 0,
        len: 0,
    };
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        match bits.take(2)? {
            0 => {
                bits.buf = 0;
                bits.len = 0;
                let h = data.get(bits.pos..bits.pos + 4)?;
                let n = usize::from(u16::from_le_bytes([h[0], h[1]]));
                bits.pos += 4;
                out.extend_from_slice(data.get(bits.pos..bits.pos + n)?);
                bits.pos += n;
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                codes(
                    &mut bits,
                    &Huffman::new(&l),
                    &Huffman::new(&[5u8; 30]),
                    &mut out,
                )?;
            }
            2 => {
                let (lit, dist) = dynamic_tables(&mut bits)?;
                codes(&mut bits, &lit, &dist, &mut out)?;
            }
            _ => return None,
        }
        if last {
            return Some(out);
        }
    }
}

/// Contenitore gzip (RFC 1952): salta l'intestazione e controlla la lunghezza finale.
fn gunzip(data: &[u8]) -> Option<Vec<u8>> {
    if data.get(..3)? != [0x1f, 0x8b, 8] {
        return None;
    }
    let flags = *data.get(3)?;
    let mut p = 10;
    if flags & 4 != 0 {
        p += 2 + usize::from(u16::from_le_bytes([*data.get(p)?, *data.get(p + 1)?]));
    }
    for bit in [8, 16] {
        if flags & bit != 0 {
            p += data.get(p..)?.iter().position(|&b| b == 0)? + 1;
        }
    }
    if flags & 2 != 0 {
        p += 2;
    }
    let out = inflate(data.get(p..data.len().checked_sub(8)?)?)?;
    let tail = data.get(data.len() - 4..)?;
    let size = u32::from_le_bytes(tail.try_into().ok()?);
    (size == out.len() as u32).then_some(out)
}

// ---- Vocabolario e BPE ----

fn base64(s: &[u8]) -> Vec<u8> {
    let (mut acc, mut n) = (0u32, 0u32);
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    for &c in s {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => break,
        };
        acc = ((acc << 6) | u32::from(v)) & 0x00ff_ffff;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((acc >> n) as u8);
        }
    }
    out
}

fn ranks() -> &'static HashMap<Vec<u8>, u32> {
    static RANKS: OnceLock<HashMap<Vec<u8>, u32>> = OnceLock::new();
    RANKS.get_or_init(|| {
        let data = gunzip(VOCAB_GZ).expect("vocabolario o200k_base incluso nel binario");
        data.split(|&b| b == b'\n')
            .filter_map(|line| {
                let mut it = line.split(|&b| b == b' ');
                let token = base64(it.next()?);
                let rank = std::str::from_utf8(it.next()?).ok()?.trim().parse().ok()?;
                Some((token, rank))
            })
            .collect()
    })
}

/// Numero di token di un pezzo: fonde la coppia adiacente di rango minimo finche' puo'.
fn merge_count(piece: &[u8], ranks: &HashMap<Vec<u8>, u32>) -> usize {
    if piece.len() < 2 || ranks.contains_key(piece) {
        return 1;
    }
    let mut cuts: Vec<usize> = (0..=piece.len()).collect();
    loop {
        let best = (0..cuts.len().saturating_sub(2))
            .filter_map(|i| {
                ranks
                    .get(&piece[cuts[i]..cuts[i + 2]])
                    .map(|&r| (r, i))
            })
            .min();
        match best {
            Some((_, i)) => {
                cuts.remove(i + 1);
            }
            None => return cuts.len() - 1,
        }
    }
}

// ---- Divisione in pezzi (il `pat_str` di o200k_base) ----

fn is_mark(c: char) -> bool {
    ('\u{0300}'..='\u{036f}').contains(&c)
}

fn is_letter(c: char) -> bool {
    c.is_alphabetic()
}

/// `\p{Lu}\p{Lt}\p{Lm}\p{Lo}\p{M}`: lettere non minuscole.
fn upperish(c: char) -> bool {
    (is_letter(c) && !c.is_lowercase()) || is_mark(c)
}

/// `\p{Ll}\p{Lm}\p{Lo}\p{M}`: lettere non maiuscole.
fn lowerish(c: char) -> bool {
    (is_letter(c) && !c.is_uppercase()) || is_mark(c)
}

fn skip(s: &[char], mut i: usize, f: impl Fn(char) -> bool) -> usize {
    while i < s.len() && f(s[i]) {
        i += 1;
    }
    i
}

fn contraction(s: &[char], i: usize) -> usize {
    if s.get(i) != Some(&'\'') {
        return i;
    }
    let low = |k: usize| s.get(k).map(char::to_ascii_lowercase);
    match (low(i + 1), low(i + 2)) {
        (Some('r'), Some('e')) | (Some('v'), Some('e')) | (Some('l'), Some('l')) => i + 3,
        (Some('s' | 't' | 'm' | 'd'), _) => i + 2,
        _ => i,
    }
}

/// Prime due alternative: `U* L+` oppure `U+ L*`, con al piu' un prefisso.
fn word(s: &[char], i: usize, need_lower: bool) -> Option<usize> {
    let prefix_ok = |c: char| c != '\r' && c != '\n' && !is_letter(c) && !c.is_numeric();
    let mut starts = Vec::with_capacity(2);
    if prefix_ok(s[i]) {
        starts.push(i + 1);
    }
    starts.push(i);
    for st in starts {
        let up = skip(s, st, upperish);
        let end = if need_lower {
            if up < s.len() && lowerish(s[up]) {
                Some(skip(s, up, lowerish))
            } else {
                // `U*` restituisce l'ultimo carattere che vale anche come `L`
                (st..up)
                    .rev()
                    .find(|&k| lowerish(s[k]))
                    .map(|k| skip(s, k, lowerish))
            }
        } else {
            (up > st).then(|| skip(s, up, lowerish))
        };
        if let Some(e) = end {
            return Some(contraction(s, e));
        }
    }
    None
}

fn next_piece(s: &[char], i: usize) -> usize {
    if let Some(e) = word(s, i, true).or_else(|| word(s, i, false)) {
        return e;
    }
    let c = s[i];
    if c.is_numeric() {
        return skip(s, i, char::is_numeric).min(i + 3);
    }
    // ` ?[^\s\p{L}\p{N}]+[\r\n/]*`
    let punct = |c: char| !c.is_whitespace() && !is_letter(c) && !c.is_numeric();
    let st = if c == ' ' { i + 1 } else { i };
    let e = skip(s, st, punct);
    if e > st {
        return skip(s, e, |c| matches!(c, '\r' | '\n' | '/'));
    }
    // spazi: fino all'ultimo a capo, altrimenti tutti meno quello che precede una parola
    let ws = skip(s, i, char::is_whitespace);
    if let Some(k) = (i..ws).rev().find(|&k| matches!(s[k], '\r' | '\n')) {
        return k + 1;
    }
    if ws < s.len() && ws - i >= 2 {
        ws - 1
    } else {
        ws.max(i + 1)
    }
}

fn encode_len(text: &str) -> usize {
    let s: Vec<char> = text.chars().collect();
    let ranks = ranks();
    let (mut i, mut n) = (0, 0);
    while i < s.len() {
        let e = next_piece(&s, i);
        let piece: String = s[i..e].iter().collect();
        n += merge_count(piece.as_bytes(), ranks);
        i = e;
    }
    n
}

/// Toglie commenti `/* */` e `//`, righe vuote e spazi finali (come lo script).
fn clean(source: &str) -> String {
    let mut no_block = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(a) = rest.find("/*") {
        let Some(b) = rest[a + 2..].find("*/") else {
            break;
        };
        no_block.push_str(&rest[..a]);
        rest = &rest[a + 2 + b + 2..];
    }
    no_block.push_str(rest);
    no_block
        .split('\n')
        .map(|l| l.find("//").map_or(l, |i| &l[..i]).trim_end())
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Token `o200k_base` di un sorgente `.sloth`.
pub fn count(source: &str) -> usize {
    encode_len(&clean(source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocabulary_loads() {
        assert!(ranks().len() > 190_000);
    }

    #[test]
    fn simple_strings() {
        assert_eq!(count("hello world"), 2);
        assert_eq!(count("// solo commento\n\n"), 0);
    }

    /// Confronto con `scripts/measure_baseline.py` (richiede `python3` e `tiktoken`).
    #[test]
    #[ignore = "richiede python3 con tiktoken==0.14.0"]
    fn matches_measure_baseline() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for dir in ["examples", "docs/cookbook"] {
            for entry in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|x| x != "sloth") {
                    continue;
                }
                let py = "import sys; sys.path.insert(0,'scripts'); import measure_baseline as m; \
                          print(m.bpe_count(m.load_bpe(), open(sys.argv[1], encoding='utf-8').read()))";
                let out = std::process::Command::new("python3")
                    .current_dir(&root)
                    .args(["-c", py])
                    .arg(&path)
                    .output()
                    .unwrap();
                let want: usize = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap();
                let got = count(&std::fs::read_to_string(&path).unwrap());
                assert_eq!(got, want, "{}", path.display());
            }
        }
    }
}
