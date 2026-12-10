// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Conversioni colore deterministiche (M-40b3): solo operazioni IEEE esatte e `libm`.
//! Oklab: Bjorn Ottosson, https://bottosson.github.io/posts/oklab/

fn decode(byte: u32) -> f64 {
    let c = byte as f64 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn encode(x: f64) -> u32 {
    let x = if x.is_nan() { 0.0 } else { x.clamp(0.0, 1.0) };
    let v = if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * libm::pow(x, 1.0 / 2.4) - 0.055
    };
    let q = (v * 255.0 + 0.5).floor();
    if q >= 255.0 { 255 } else { q as u32 }
}

fn srgb_to_oklab(r: u32, g: u32, b: u32) -> [f64; 3] {
    let (r, g, b) = (decode(r), decode(g), decode(b));
    let l = 0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b;
    let m = 0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b;
    let s = 0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b;
    let (l, m, s) = (libm::cbrt(l), libm::cbrt(m), libm::cbrt(s));
    [
        0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s,
    ]
}

fn oklab_to_linear(lab: [f64; 3]) -> [f64; 3] {
    let [ll, a, b] = lab;
    let l_ = ll + 0.396_337_777_4 * a + 0.215_803_757_3 * b;
    let m_ = ll - 0.105_561_345_8 * a - 0.063_854_172_8 * b;
    let s_ = ll - 0.089_484_177_5 * a - 1.291_485_548_0 * b;
    let (l, m, s) = (l_ * l_ * l_, m_ * m_ * m_, s_ * s_ * s_);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

fn in_gamut(rgb: [f64; 3]) -> bool {
    rgb.iter().all(|v| *v >= -1e-6 && *v <= 1.0 + 1e-6)
}

fn pack(lin: [f64; 3], a: u32) -> u32 {
    (encode(lin[0]) << 24) | (encode(lin[1]) << 16) | (encode(lin[2]) << 8) | a
}

/// `l` in 0..=1, `c` >= 0, `h` in radianti, `a` in 0..=255 -> `0xRRGGBBAA`.
/// Fuori gamut: croma ridotto con bisezione a 24 passi fissi.
pub(crate) fn oklch_to_rgba(l: f64, c: f64, h: f64, a: u32) -> u32 {
    let (sin_h, cos_h) = (libm::sin(h), libm::cos(h));
    let lin = |c: f64| oklab_to_linear([l, c * cos_h, c * sin_h]);
    let mut chroma = c;
    if !in_gamut(lin(c)) {
        let (mut lo, mut hi) = (0.0_f64, c);
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            if in_gamut(lin(mid)) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        chroma = lo;
    }
    pack(lin(chroma), a)
}

/// Interpolazione in Oklab (alpha lineare); `t` in 0..=1 gia' validato.
pub(crate) fn mix_oklab(a: u32, b: u32, t: f64) -> u32 {
    let la = srgb_to_oklab(a >> 24, (a >> 16) & 0xFF, (a >> 8) & 0xFF);
    let lb = srgb_to_oklab(b >> 24, (b >> 16) & 0xFF, (b >> 8) & 0xFF);
    let lab = [
        la[0] + (lb[0] - la[0]) * t,
        la[1] + (lb[1] - la[1]) * t,
        la[2] + (lb[2] - la[2]) * t,
    ];
    let (xa, xb) = ((a & 0xFF) as f64, (b & 0xFF) as f64);
    let alpha = (xa + (xb - xa) * t + 0.5).floor();
    let alpha = if alpha >= 255.0 { 255 } else { alpha as u32 };
    pack(oklab_to_linear(lab), alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(c: u32, shift: u32) -> i32 {
        ((c >> shift) & 0xFF) as i32
    }

    #[test]
    fn oklch_extremes() {
        assert_eq!(oklch_to_rgba(0.0, 0.0, 0.0, 255), 0x0000_00FF);
        assert_eq!(oklch_to_rgba(1.0, 0.0, 0.0, 255), 0xFFFF_FFFF);
    }

    #[test]
    fn oklab_roundtrip_within_one_step() {
        for c in [0x2288_CCFFu32, 0xFF00_00FF, 0x1234_56FF, 0xF0F0_10FF] {
            let r = mix_oklab(c, c, 0.0);
            for s in [24, 16, 8] {
                assert!((ch(c, s) - ch(r, s)).abs() <= 1, "{c:08X} -> {r:08X}");
            }
        }
    }

    #[test]
    fn oklab_midpoint_black_white_is_gray() {
        let m = mix_oklab(0x0000_00FF, 0xFFFF_FFFF, 0.5);
        assert_eq!(ch(m, 24), ch(m, 16));
        assert_eq!(ch(m, 16), ch(m, 8));
        assert!((ch(m, 24) - 99).abs() <= 1, "{m:08X}");
    }

    #[test]
    fn out_of_gamut_chroma_is_reduced_and_deterministic() {
        let h = 140.0_f64.to_radians();
        let a = oklch_to_rgba(0.9, 0.4, h, 255);
        let b = oklch_to_rgba(0.9, 0.4, h, 255);
        assert_eq!(a, b);
        assert_eq!(a & 0xFF, 255);
    }
}
