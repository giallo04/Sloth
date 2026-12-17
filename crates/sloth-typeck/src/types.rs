// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Tipi statici, ruoli `body`/`void` e compatibilità di Sloth v1.2 (§6.5, §7.4).

use sloth_units::Dim;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolidRole {
    Body,
    Void,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    Bool,
    Int,
    Num,
    Str,
    Qty(Dim),
    Dim,
    Fit,
    Shape2,
    Path2,
    Path3,
    Field,
    Color,
    Solid(SolidRole),
    Frame,
    BBox,
    Range,
    Vec2(Dim),
    Vec3(Dim),
    List(Box<Ty>),
    Record(BTreeMap<String, Ty>),
    Error,
}

impl Ty {
    pub const LENGTH: Ty = Ty::Qty(Dim::LENGTH);
    pub const ANGLE: Ty = Ty::Qty(Dim::ANGLE);
    pub const AREA: Ty = Ty::Qty(Dim::AREA);
    pub const VOLUME: Ty = Ty::Qty(Dim::VOLUME);
    pub const MASS: Ty = Ty::Qty(Dim::MASS);

    /// Tipo di una grandezza di dimensione `d`: `Num` se adimensionale.
    pub fn from_dim(d: Dim) -> Ty {
        if d == Dim::NUM { Ty::Num } else { Ty::Qty(d) }
    }

    pub fn is_solid(&self) -> bool {
        matches!(self, Ty::Solid(_))
    }

    pub fn can_coerce_to(&self, expected: &Ty, is_zero_literal: bool) -> bool {
        if self == expected || matches!(self, Ty::Error) || matches!(expected, Ty::Error) {
            return true;
        }
        match (self, expected) {
            // Int -> Num
            (Ty::Int, Ty::Num) => true,
            // Zero polimorfo (solo letterale intero `0` -> qualsiasi quantità)
            (Ty::Int, Ty::Qty(_)) if is_zero_literal => true,
            // Dim -> Length
            (Ty::Dim, Ty::Qty(Dim::LENGTH)) => true,
            // Fit accetta Length o Str enum (validato a parte con E4013)
            (Ty::Qty(Dim::LENGTH), Ty::Fit) | (Ty::Str, Ty::Fit) => true,
            // Vec2/Vec3 -> List<Qty(d)>
            (Ty::Vec2(d), Ty::List(inner)) | (Ty::Vec3(d), Ty::List(inner)) => {
                **inner == Ty::Qty(*d)
            }
            // Field -> Solid(Body) implicito (D-20, A6); il contrario mai.
            (Ty::Field, Ty::Solid(SolidRole::Body)) => true,
            // Any Solid -> Solid(_) quando il ruolo è accettato
            (Ty::Solid(_), Ty::Solid(_)) => false,
            _ => false,
        }
    }
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ty::Bool => write!(f, "Bool"),
            Ty::Int => write!(f, "Int"),
            Ty::Num => write!(f, "Num"),
            Ty::Str => write!(f, "Str"),
            Ty::Qty(d) => match *d {
                Dim::LENGTH => write!(f, "Length"),
                Dim::ANGLE => write!(f, "Angle"),
                Dim::AREA => write!(f, "Area"),
                Dim::VOLUME => write!(f, "Volume"),
                Dim::MASS => write!(f, "Mass"),
                Dim::NUM => write!(f, "Num"),
                other => write!(f, "Qty{other}"),
            },
            Ty::Dim => write!(f, "Dim"),
            Ty::Fit => write!(f, "Fit"),
            Ty::Shape2 => write!(f, "Shape2"),
            Ty::Path2 => write!(f, "Path2"),
            Ty::Path3 => write!(f, "Path3"),
            Ty::Field => write!(f, "Field"),
            Ty::Color => write!(f, "Color"),
            Ty::Solid(SolidRole::Body) => write!(f, "Solid(body)"),
            Ty::Solid(SolidRole::Void) => write!(f, "Solid(void)"),
            Ty::Frame => write!(f, "Frame"),
            Ty::BBox => write!(f, "BBox"),
            Ty::Range => write!(f, "Range"),
            Ty::Vec2(d) => write!(f, "Vec2<{}>", Ty::Qty(*d)),
            Ty::Vec3(d) => write!(f, "Vec3<{}>", Ty::Qty(*d)),
            Ty::List(inner) => write!(f, "List<{inner}>"),
            Ty::Record(fields) => {
                write!(f, "{{ ")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                write!(f, " }}")
            }
            Ty::Error => write!(f, "<error>"),
        }
    }
}

#[cfg(test)]
mod record_display_tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn record_display_lists_fields() {
        let mut m = BTreeMap::new();
        m.insert("a".to_string(), Ty::LENGTH);
        m.insert("b".to_string(), Ty::Bool);
        assert_eq!(Ty::Record(m).to_string(), "{ a: Length, b: Bool }");
    }
}
