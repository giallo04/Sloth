// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Hashing strutturale deterministico BLAKE3 per l'IR geometrico di Sloth (M-06).

use serde::{Deserialize, Serialize};
use std::fmt;

/// Digest BLAKE3 a 256 bit che identifica univocamente la semantica geometrica di un nodo IR.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct IrHash(pub [u8; 32]);

impl IrHash {
    pub fn to_hex(&self) -> String {
        let mut s = String::with_capacity(64);
        for b in &self.0 {
            use std::fmt::Write;
            let _ = write!(s, "{b:02x}");
        }
        s
    }

    pub fn short_hex(&self) -> String {
        self.to_hex()[..12].to_string()
    }
}

impl fmt::Debug for IrHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IrHash({})", self.short_hex())
    }
}

impl fmt::Display for IrHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// Normalizza un `f64` per l'hashing deterministico:
/// - `-0.0` diventa `+0.0`
/// - `NaN` vengono mappati a una rappresentazione canonica unica
pub fn canonical_f64_bits(v: f64) -> u64 {
    if v == 0.0 {
        0.0f64.to_bits()
    } else if v.is_nan() {
        f64::NAN.to_bits()
    } else {
        v.to_bits()
    }
}

pub struct IrHasher {
    inner: blake3::Hasher,
}

impl IrHasher {
    pub fn new(tag: &str) -> Self {
        let mut inner = blake3::Hasher::new();
        inner.update(b"sloth.ir.v1:");
        inner.update(&(tag.len() as u32).to_le_bytes());
        inner.update(tag.as_bytes());
        Self { inner }
    }

    pub fn update_f64(&mut self, v: f64) {
        self.inner.update(&canonical_f64_bits(v).to_le_bytes());
    }

    pub fn update_f64_slice(&mut self, vals: &[f64]) {
        self.inner.update(&(vals.len() as u32).to_le_bytes());
        for &v in vals {
            self.update_f64(v);
        }
    }

    pub fn update_u32(&mut self, v: u32) {
        self.inner.update(&v.to_le_bytes());
    }

    pub fn update_i64(&mut self, v: i64) {
        self.inner.update(&v.to_le_bytes());
    }

    pub fn update_bool(&mut self, v: bool) {
        self.inner.update(&[u8::from(v)]);
    }

    pub fn update_hash(&mut self, h: &IrHash) {
        self.inner.update(&h.0);
    }

    pub fn update_hashes(&mut self, hashes: &[IrHash]) {
        self.inner.update(&(hashes.len() as u32).to_le_bytes());
        for h in hashes {
            self.update_hash(h);
        }
    }

    pub fn finalize(self) -> IrHash {
        IrHash(*self.inner.finalize().as_bytes())
    }
}
