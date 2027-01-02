// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `sloth patch <file> <addr> <val>`: modifica chirurgica del valore di una `const` o di un
//! `param` (M4 T4). Indirizzi: `const.NOME` e `param.NOME`. Cambia solo l'espressione di
//! inizializzazione: il resto del file resta identico byte per byte.

/// Sostituisce l'inizializzatore di `addr` con `val`.
pub fn apply_patch(src: &str, addr: &str, val: &str) -> Result<String, String> {
    let (kind, name) = addr
        .split_once('.')
        .filter(|(k, n)| matches!(*k, "const" | "param") && !n.is_empty())
        .ok_or_else(|| format!("indirizzo `{addr}` non valido: usa `const.NOME` o `param.NOME`"))?;
    if val.trim().is_empty() || val.contains(';') || val.contains('\n') {
        return Err("il valore deve essere una singola espressione senza `;`".to_string());
    }
    let b = src.as_bytes();
    let head = format!("{kind} {name}");
    let mut hit = None;
    let mut from = 0;
    while let Some(off) = src[from..].find(&head) {
        let at = from + off;
        let line_start = src[..at].rfind('\n').map_or(0, |i| i + 1);
        let after = at + head.len();
        let boundary = b
            .get(after)
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || *c == b'_'));
        if src[line_start..at].trim().is_empty() && boundary {
            if hit.is_some() {
                return Err(format!("`{addr}` compare piu' volte"));
            }
            hit = Some(after);
        }
        from = at + head.len();
    }
    let after = hit.ok_or_else(|| format!("indirizzo `{addr}` inesistente"))?;
    // `=` dopo il nome (e dopo l'eventuale tipo), poi fino a `;` o, per i param, ` in `.
    let eq = src[after..]
        .find('=')
        .map(|i| after + i)
        .ok_or_else(|| format!("`{addr}` senza inizializzatore"))?;
    let (mut depth, mut in_str, mut end) = (0i32, false, None);
    let mut i = eq + 1;
    while i < b.len() {
        let c = b[i];
        if in_str {
            in_str = c != b'"';
        } else {
            match c {
                b'"' => in_str = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth -= 1,
                b';' if depth == 0 => {
                    end = Some(i);
                    break;
                }
                b' ' if depth == 0 && kind == "param" && src[i..].starts_with(" in ") => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        i += 1;
    }
    let end = end.ok_or_else(|| format!("fine dell'inizializzatore di `{addr}` non trovata"))?;
    Ok(format!("{} {}{}", &src[..=eq], val.trim(), &src[end..]))
}

#[cfg(test)]
mod tests {
    use super::apply_patch;

    const SRC: &str = "sloth 1.2;\nconst w: Length = 20mm;\nparam d: Length = 30mm in 10mm..60mm;\nconst wall: Length = 2mm;\n";

    #[test]
    fn patches_const_and_keeps_the_rest_identical() {
        let r = apply_patch(SRC, "const.w", "35mm").unwrap();
        assert_eq!(r, SRC.replace("= 20mm;", "= 35mm;"));
    }

    #[test]
    fn patches_param_before_its_range() {
        let r = apply_patch(SRC, "param.d", "45mm").unwrap();
        assert!(r.contains("param d: Length = 45mm in 10mm..60mm;"), "{r}");
    }

    #[test]
    fn name_prefix_does_not_match_longer_names() {
        let r = apply_patch(SRC, "const.wall", "3mm").unwrap();
        assert!(r.contains("const w: Length = 20mm;") && r.contains("const wall: Length = 3mm;"));
    }

    #[test]
    fn errors_are_explicit() {
        assert!(
            apply_patch(SRC, "const.zz", "1mm")
                .unwrap_err()
                .contains("inesistente")
        );
        assert!(
            apply_patch(SRC, "oops", "1mm")
                .unwrap_err()
                .contains("non valido")
        );
        assert!(apply_patch(SRC, "const.w", "1mm; evil").is_err());
    }
}
