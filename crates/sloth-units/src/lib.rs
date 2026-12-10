// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Algebra delle dimensioni e tabella delle unità (spec §6.4).
//!
//! Una dimensione è la terna `(l, a, m)` di esponenti interi di lunghezza, angolo e massa.
//! Unità canoniche: mm, rad, g. Gli intermedi di `*` e `/` restano entro
//! `l ∈ [-3,3]`, `a ∈ [-1,1]`, `m ∈ [-1,1]`, altrimenti `FRM-E4003`.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Dim {
    pub l: i8,
    pub a: i8,
    pub m: i8,
}

/// Errori dell'algebra delle dimensioni, mappabili sui codici del catalogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DimError {
    /// FRM-E4003: esponente fuori range.
    ExponentOutOfRange,
    /// FRM-E4004: `sqrt` di dimensione con esponente dispari.
    OddSqrt,
}

impl DimError {
    pub fn code(self) -> &'static str {
        match self {
            DimError::ExponentOutOfRange => "E4003",
            DimError::OddSqrt => "E4004",
        }
    }
}

impl Dim {
    pub const NUM: Dim = Dim { l: 0, a: 0, m: 0 };
    pub const LENGTH: Dim = Dim { l: 1, a: 0, m: 0 };
    pub const AREA: Dim = Dim { l: 2, a: 0, m: 0 };
    pub const VOLUME: Dim = Dim { l: 3, a: 0, m: 0 };
    pub const ANGLE: Dim = Dim { l: 0, a: 1, m: 0 };
    pub const MASS: Dim = Dim { l: 0, a: 0, m: 1 };

    fn in_range(self) -> bool {
        (-3..=3).contains(&self.l) && (-1..=1).contains(&self.a) && (-1..=1).contains(&self.m)
    }

    fn checked(self) -> Result<Dim, DimError> {
        if self.in_range() {
            Ok(self)
        } else {
            Err(DimError::ExponentOutOfRange)
        }
    }

    /// `*` somma gli esponenti.
    pub fn checked_mul(self, o: Dim) -> Result<Dim, DimError> {
        // i8 con valori già in range: la somma non va in overflow
        Dim {
            l: self.l + o.l,
            a: self.a + o.a,
            m: self.m + o.m,
        }
        .checked()
    }

    /// `/` sottrae gli esponenti.
    pub fn checked_div(self, o: Dim) -> Result<Dim, DimError> {
        Dim {
            l: self.l - o.l,
            a: self.a - o.a,
            m: self.m - o.m,
        }
        .checked()
    }

    /// Potenza intera (`pow(x, n)`).
    pub fn powi(self, n: i32) -> Result<Dim, DimError> {
        let f = |e: i8| -> Result<i8, DimError> {
            let v = i32::from(e) * n;
            i8::try_from(v).map_err(|_| DimError::ExponentOutOfRange)
        };
        Dim {
            l: f(self.l)?,
            a: f(self.a)?,
            m: f(self.m)?,
        }
        .checked()
    }

    /// `sqrt`: richiede esponenti pari (E4004).
    pub fn sqrt(self) -> Result<Dim, DimError> {
        if self.l % 2 != 0 || self.a % 2 != 0 || self.m % 2 != 0 {
            return Err(DimError::OddSqrt);
        }
        Ok(Dim {
            l: self.l / 2,
            a: self.a / 2,
            m: self.m / 2,
        })
    }

    pub fn is_num(self) -> bool {
        self == Dim::NUM
    }
}

impl fmt::Display for Dim {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Dim::NUM => write!(f, "Num"),
            Dim::LENGTH => write!(f, "Length"),
            Dim::AREA => write!(f, "Area"),
            Dim::VOLUME => write!(f, "Volume"),
            Dim::ANGLE => write!(f, "Angle"),
            Dim::MASS => write!(f, "Mass"),
            Dim { l, a, m } => write!(f, "Qty[{l},{a},{m}]"),
        }
    }
}

/// Unità nota: dimensione e fattore verso l'unità canonica.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    pub name: &'static str,
    pub dim: Dim,
    pub factor: f64,
}

pub const UNITS: &[Unit] = &[
    Unit {
        name: "um",
        dim: Dim::LENGTH,
        factor: 0.001,
    },
    Unit {
        name: "mm",
        dim: Dim::LENGTH,
        factor: 1.0,
    },
    Unit {
        name: "cm",
        dim: Dim::LENGTH,
        factor: 10.0,
    },
    Unit {
        name: "m",
        dim: Dim::LENGTH,
        factor: 1000.0,
    },
    Unit {
        name: "inch",
        dim: Dim::LENGTH,
        factor: 25.4,
    },
    Unit {
        name: "deg",
        dim: Dim::ANGLE,
        factor: std::f64::consts::PI / 180.0,
    },
    Unit {
        name: "rad",
        dim: Dim::ANGLE,
        factor: 1.0,
    },
    Unit {
        name: "turn",
        dim: Dim::ANGLE,
        factor: 2.0 * std::f64::consts::PI,
    },
    Unit {
        name: "mm2",
        dim: Dim::AREA,
        factor: 1.0,
    },
    Unit {
        name: "cm2",
        dim: Dim::AREA,
        factor: 100.0,
    },
    Unit {
        name: "mm3",
        dim: Dim::VOLUME,
        factor: 1.0,
    },
    Unit {
        name: "cm3",
        dim: Dim::VOLUME,
        factor: 1000.0,
    },
    Unit {
        name: "ml",
        dim: Dim::VOLUME,
        factor: 1000.0,
    },
    Unit {
        name: "g",
        dim: Dim::MASS,
        factor: 1.0,
    },
    Unit {
        name: "kg",
        dim: Dim::MASS,
        factor: 1000.0,
    },
];

pub fn lookup_unit(name: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|u| u.name == name)
}

/// Valore nell'unità canonica (mm, rad, g, mm², mm³).
pub fn to_canonical(value: f64, unit: &Unit) -> f64 {
    value * unit.factor
}

/// Distanza di Levenshtein (su byte: i nomi di unità sono ASCII).
pub fn levenshtein(a: &str, b: &str) -> usize {
    let a = a.as_bytes();
    let b = b.as_bytes();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, &ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1];
        for (j, &cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// Suggerimento per un'unità sconosciuta (E4/E1004): nome più vicino con distanza ≤ 2.
/// Alias comuni (`in`, `inches`, `degree`, `millimeter`...) puntano all'unità canonica.
/// A parità di distanza vince l'ordine della tabella (deterministico).
pub fn suggest_unit(name: &str) -> Option<&'static str> {
    let lower = name.to_ascii_lowercase();
    let alias = match lower.as_str() {
        "in" | "inches" | "inchs" => Some("inch"),
        "degree" | "degrees" | "degs" => Some("deg"),
        "radian" | "radians" | "rads" => Some("rad"),
        "millimeter" | "millimeters" | "millimetre" | "millimetres" | "mms" => Some("mm"),
        "centimeter" | "centimeters" | "centimetre" | "centimetres" => Some("cm"),
        "meter" | "meters" | "metre" | "metres" => Some("m"),
        "micron" | "microns" | "µm" => Some("um"),
        "gram" | "grams" | "gr" => Some("g"),
        "kilogram" | "kilograms" | "kgs" => Some("kg"),
        "turns" => Some("turn"),
        "milliliter" | "millilitre" => Some("ml"),
        _ => None,
    };
    if alias.is_some() {
        return alias;
    }
    let mut best: Option<(usize, &'static str)> = None;
    for u in UNITS {
        // distanza calcolata anche sul nome in minuscolo (`MM` → `mm`)
        let d = levenshtein(&lower, u.name);
        if d <= 2 && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, u.name));
        }
    }
    best.map(|(_, n)| n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn algebra_basic() {
        assert_eq!(Dim::LENGTH.checked_mul(Dim::LENGTH), Ok(Dim::AREA));
        assert_eq!(Dim::AREA.checked_mul(Dim::LENGTH), Ok(Dim::VOLUME));
        assert_eq!(Dim::LENGTH.checked_div(Dim::LENGTH), Ok(Dim::NUM));
        assert_eq!(Dim::VOLUME.checked_div(Dim::AREA), Ok(Dim::LENGTH));
        assert_eq!(
            Dim::NUM.checked_div(Dim::LENGTH),
            Ok(Dim { l: -1, a: 0, m: 0 })
        );
    }

    #[test]
    fn exponent_range_e4003() {
        assert_eq!(
            Dim::VOLUME.checked_mul(Dim::LENGTH),
            Err(DimError::ExponentOutOfRange)
        );
        assert_eq!(
            Dim::ANGLE.checked_mul(Dim::ANGLE),
            Err(DimError::ExponentOutOfRange)
        );
        assert_eq!(
            Dim::MASS.checked_mul(Dim::MASS),
            Err(DimError::ExponentOutOfRange)
        );
        assert_eq!(DimError::ExponentOutOfRange.code(), "E4003");
        // limiti inclusi: -3 ok, -4 no
        let m3 = Dim { l: -3, a: 0, m: 0 };
        assert_eq!(Dim::NUM.checked_div(Dim::VOLUME), Ok(m3));
        assert!(m3.checked_div(Dim::LENGTH).is_err());
    }

    #[test]
    fn powi_and_sqrt() {
        assert_eq!(Dim::LENGTH.powi(2), Ok(Dim::AREA));
        assert_eq!(Dim::LENGTH.powi(4), Err(DimError::ExponentOutOfRange));
        assert_eq!(Dim::LENGTH.powi(0), Ok(Dim::NUM));
        assert_eq!(Dim::AREA.sqrt(), Ok(Dim::LENGTH));
        assert_eq!(Dim::LENGTH.sqrt(), Err(DimError::OddSqrt));
        assert_eq!(DimError::OddSqrt.code(), "E4004");
        assert_eq!(Dim::NUM.sqrt(), Ok(Dim::NUM));
    }

    #[test]
    fn display_names() {
        assert_eq!(Dim::LENGTH.to_string(), "Length");
        assert_eq!(Dim::NUM.to_string(), "Num");
        assert_eq!(Dim { l: -1, a: 0, m: 0 }.to_string(), "Qty[-1,0,0]");
    }

    #[test]
    fn unit_table_matches_spec() {
        assert_eq!(UNITS.len(), 15);
        let mm = lookup_unit("mm").unwrap();
        assert_eq!(to_canonical(2.0, mm), 2.0);
        assert_eq!(to_canonical(1.0, lookup_unit("inch").unwrap()), 25.4);
        assert_eq!(
            to_canonical(180.0, lookup_unit("deg").unwrap()),
            std::f64::consts::PI
        );
        assert_eq!(
            to_canonical(1.0, lookup_unit("turn").unwrap()),
            2.0 * std::f64::consts::PI
        );
        assert_eq!(lookup_unit("ml").unwrap().dim, Dim::VOLUME);
        assert_eq!(lookup_unit("kg").unwrap().factor, 1000.0);
        assert!(lookup_unit("mn").is_none());
    }

    #[test]
    fn suggestions() {
        assert_eq!(suggest_unit("in"), Some("inch"));
        assert_eq!(suggest_unit("mn"), Some("mm"));
        assert_eq!(suggest_unit("degs"), Some("deg"));
        assert_eq!(suggest_unit("MM"), Some("mm"));
        assert_eq!(suggest_unit("inche"), Some("inch"));
        assert_eq!(suggest_unit("xyzzyxyz"), None);
        assert_eq!(levenshtein("kitten", "sitting"), 3);
    }
}
