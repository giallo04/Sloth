//! M-49: Operazioni superficiali, timbri/heightmap, panel lines, emboss/engrave.

use crate::stdlib::{EvalArg, EvalContext, get_arg, resolve_field_solid};
use crate::value::{SolidVal, Value};
use forma_ir::{IrOp, NodeId};
use std::path::Path;

fn target_to_field(
    v: &Value,
    ctx: &mut EvalContext<'_>,
    who: &str,
) -> Result<(NodeId, bool), String> {
    match v {
        Value::Field(id) => Ok((*id, true)),
        Value::Solid(s) => {
            let f = ctx
                .arena
                .field_from_solid(s.node)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok((f, false))
        }
        _ => Err(format!("E4010: `{who}` expects a `Field` or `Solid`")),
    }
}

fn finish_target(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    field_id: NodeId,
    is_field: bool,
) -> Result<Value, String> {
    if is_field {
        Ok(Value::Field(field_id))
    } else {
        let quality = get_arg(args, usize::MAX, "quality");
        let explicit = get_arg(args, usize::MAX, "cell");
        resolve_field_solid(ctx, field_id, quality, explicit)
    }
}

/// `panel_cut(target, path, width:, depth:, bevel:, quality:, cell:)` (e alias `groove_along`).
pub(crate) fn eval_panel_cut(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let tv = get_arg(args, 0, "target").ok_or("E5313: missing `target` in `panel_cut`")?;
    let (field_id, is_field) = target_to_field(tv, ctx, "panel_cut")?;
    let path_id = match get_arg(args, 1, "path") {
        Some(Value::Path(id)) => *id,
        Some(_) => return Err("E4010: `path` in `panel_cut` expects a `Path3`".into()),
        None => return Err("E5313: missing `path` in `panel_cut`".into()),
    };
    let width = get_arg(args, usize::MAX, "width")
        .and_then(Value::as_f64)
        .unwrap_or(1.0);
    let depth = get_arg(args, usize::MAX, "depth")
        .and_then(Value::as_f64)
        .unwrap_or(0.6);
    let bevel = get_arg(args, usize::MAX, "bevel")
        .and_then(Value::as_f64)
        .unwrap_or(0.3);
    let out = ctx
        .arena
        .field_panel_cut(field_id, path_id, width, depth, bevel)
        .map_err(|e| format!("E5332: {e}"))?;
    finish_target(args, ctx, out, is_field)
}

/// `emboss(target, shape, frame:, depth:, quality:, cell:)` / `engrave(...)`.
pub(crate) fn eval_emboss(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    engrave: bool,
) -> Result<Value, String> {
    let who = if engrave { "engrave" } else { "emboss" };
    let tv =
        get_arg(args, 0, "target").ok_or_else(|| format!("E5313: missing `target` in `{who}`"))?;
    let (field_id, is_field) = target_to_field(tv, ctx, who)?;
    let shape = crate::shape2_fns::req_shape2(args, 1, "shape")?;
    let fr = match get_arg(args, 2, "frame") {
        None => crate::value::FrameVal::from_origin_xz([0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            .unwrap(),
        Some(Value::Frame(f)) => *f,
        Some(_) => return Err(format!("E4010: `frame` in `{who}` expects a `Frame`")),
    };
    let depth = get_arg(args, usize::MAX, "depth")
        .and_then(Value::as_f64)
        .unwrap_or(0.8);
    let out = ctx
        .arena
        .field_emboss(field_id, shape, fr.origin, fr.x, fr.y, fr.z, depth, engrave)
        .map_err(|e| format!("E5332: {e}"))?;
    finish_target(args, ctx, out, is_field)
}

fn read_heightmap_source(
    v: &Value,
    invert: bool,
    base_dir: Option<&Path>,
    who: &str,
) -> Result<(u32, u32, Vec<u8>), String> {
    let (w, h, mut px) = match v {
        Value::List(rows) => {
            if rows.len() < 2 {
                return Err(format!(
                    "E5310: `{who}` heightmap matrix needs at least 2 rows"
                ));
            }
            let h = rows.len() as u32;
            let mut w_opt: Option<usize> = None;
            let mut out = Vec::new();
            for row in rows {
                let row_vals: Vec<f64> = match row {
                    Value::List(cols) => {
                        let mut v = Vec::with_capacity(cols.len());
                        for cell in cols {
                            let val = cell.as_f64().ok_or_else(|| {
                                format!("E4010: `{who}` matrix entries must be numbers")
                            })?;
                            v.push(val);
                        }
                        v
                    }
                    Value::Vec2(v, _) => v.to_vec(),
                    Value::Vec3(v, _) => v.to_vec(),
                    _ => {
                        return Err(format!(
                            "E4010: `{who}` matrix rows must be lists of numbers"
                        ));
                    }
                };
                if row_vals.len() < 2 {
                    return Err(format!("E5310: `{who}` matrix needs at least 2 columns"));
                }
                match w_opt {
                    None => w_opt = Some(row_vals.len()),
                    Some(prev) if prev != row_vals.len() => {
                        return Err(format!("E5310: `{who}` matrix rows must have equal length"));
                    }
                    _ => {}
                }
                for val in row_vals {
                    if !val.is_finite() {
                        return Err(format!("E5310: `{who}` matrix entries must be finite"));
                    }
                    out.push((val.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
            }
            (w_opt.unwrap() as u32, h, out)
        }
        Value::Str(path_str) => {
            let p = Path::new(path_str);
            let full = if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(dir) = base_dir {
                dir.join(p)
            } else {
                p.to_path_buf()
            };
            let bytes = std::fs::read(&full)
                .map_err(|e| format!("E5310: `{who}` cannot read `{}`: {e}", full.display()))?;
            decode_image_grayscale(&bytes, who)?
        }
        _ => {
            return Err(format!(
                "E4010: `{who}` expects a file path (`Str`) or a 2D matrix (`List<List<Num>>`)"
            ));
        }
    };
    if invert {
        for b in &mut px {
            *b = 255 - *b;
        }
    }
    Ok((w, h, px))
}

/// `heightmap(source, width:, height:, depth:, base:, invert:) -> Solid`.
pub(crate) fn eval_heightmap(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let sv = get_arg(args, 0, "source").ok_or("E5313: missing `source` in `heightmap`")?;
    let invert = get_arg(args, usize::MAX, "invert")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let (w, h, pixels) = read_heightmap_source(sv, invert, ctx.base_dir.as_deref(), "heightmap")?;
    let width = get_arg(args, usize::MAX, "width")
        .and_then(Value::as_f64)
        .unwrap_or(20.0);
    let height = get_arg(args, usize::MAX, "height")
        .and_then(Value::as_f64)
        .unwrap_or(width * (h as f64) / (w as f64));
    let depth = get_arg(args, usize::MAX, "depth")
        .and_then(Value::as_f64)
        .unwrap_or(3.0);
    let base = get_arg(args, usize::MAX, "base")
        .and_then(Value::as_f64)
        .unwrap_or(1.5);

    forma_kernel::patch::heightmap_mesh(w, h, &pixels, width, height, depth, base)
        .map_err(|e| format!("E5310: {e}"))?;
    let node = ctx.arena.intern(IrOp::Heightmap {
        w,
        h,
        pixels,
        width,
        height,
        depth,
        base,
    });
    Ok(Value::Solid(SolidVal::body(node)))
}

/// `stamp(target, source, frame:, width:, height:, depth:, tiling:, invert:, quality:, cell:)`.
pub(crate) fn eval_stamp(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let tv = get_arg(args, 0, "target").ok_or("E5313: missing `target` in `stamp`")?;
    let (field_id, is_field) = target_to_field(tv, ctx, "stamp")?;
    let sv = get_arg(args, 1, "source").ok_or("E5313: missing `source` in `stamp`")?;
    let invert = get_arg(args, usize::MAX, "invert")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let (w, h, pixels) = read_heightmap_source(sv, invert, ctx.base_dir.as_deref(), "stamp")?;
    let fr = match get_arg(args, 2, "frame") {
        None => crate::value::FrameVal::from_origin_xz([0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
            .unwrap(),
        Some(Value::Frame(f)) => *f,
        Some(_) => return Err("E4010: `frame` in `stamp` expects a `Frame`".into()),
    };
    let width = get_arg(args, usize::MAX, "width")
        .and_then(Value::as_f64)
        .unwrap_or(10.0);
    let height = get_arg(args, usize::MAX, "height")
        .and_then(Value::as_f64)
        .unwrap_or(width * (h as f64) / (w as f64));
    let depth = get_arg(args, usize::MAX, "depth")
        .and_then(Value::as_f64)
        .unwrap_or(0.8);
    let tiling = get_arg(args, usize::MAX, "tiling")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let out = ctx
        .arena
        .field_stamp(
            field_id, w, h, pixels, fr.origin, fr.x, fr.y, fr.z, width, height, depth, tiling,
        )
        .map_err(|e| format!("E5332: {e}"))?;
    finish_target(args, ctx, out, is_field)
}

fn decode_image_grayscale(bytes: &[u8], who: &str) -> Result<(u32, u32, Vec<u8>), String> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        decode_png_grayscale(bytes, who)
    } else if bytes.starts_with(b"P5") || bytes.starts_with(b"P2") {
        decode_pgm(bytes, who)
    } else {
        Err(format!(
            "E5310: `{who}` unsupported image format (expected PNG or PGM P2/P5)"
        ))
    }
}

fn decode_pgm(bytes: &[u8], who: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let mut i = 0usize;
    let mut next_tok = || -> Option<String> {
        while i < bytes.len() {
            if bytes[i].is_ascii_whitespace() {
                i += 1;
            } else if bytes[i] == b'#' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            } else {
                break;
            }
        }
        let start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if start < i {
            Some(String::from_utf8_lossy(&bytes[start..i]).into_owned())
        } else {
            None
        }
    };
    let magic = next_tok().ok_or_else(|| format!("E5310: `{who}` invalid PGM header"))?;
    let w: u32 = next_tok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("E5310: `{who}` invalid PGM width"))?;
    let h: u32 = next_tok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("E5310: `{who}` invalid PGM height"))?;
    let maxval: u32 = next_tok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("E5310: `{who}` invalid PGM maxval"))?;
    if w < 2 || h < 2 || maxval == 0 {
        return Err(format!("E5310: `{who}` invalid PGM dimensions"));
    }
    let count = (w as usize) * (h as usize);
    if magic == "P5" {
        if i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i + count > bytes.len() {
            return Err(format!("E5310: `{who}` truncated PGM P5 data"));
        }
        let mut px = Vec::with_capacity(count);
        for &b in &bytes[i..i + count] {
            px.push(((b as u32 * 255) / maxval).min(255) as u8);
        }
        Ok((w, h, px))
    } else {
        let mut px = Vec::with_capacity(count);
        for _ in 0..count {
            let v: u32 = next_tok()
                .and_then(|s| s.parse().ok())
                .ok_or_else(|| format!("E5310: `{who}` truncated PGM P2 data"))?;
            px.push(((v * 255) / maxval).min(255) as u8);
        }
        Ok((w, h, px))
    }
}

fn decode_png_grayscale(bytes: &[u8], who: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let mut pos = 8usize;
    let mut w = 0u32;
    let mut h = 0u32;
    let mut bit_depth = 0u8;
    let mut color_type = 0u8;
    let mut idat = Vec::new();
    while pos + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.saturating_add(len);
        if data_end + 4 > bytes.len() {
            break;
        }
        let data = &bytes[data_start..data_end];
        if kind == b"IHDR" && data.len() >= 13 {
            w = u32::from_be_bytes(data[0..4].try_into().unwrap());
            h = u32::from_be_bytes(data[4..8].try_into().unwrap());
            bit_depth = data[8];
            color_type = data[9];
        } else if kind == b"IDAT" {
            idat.extend_from_slice(data);
        } else if kind == b"IEND" {
            break;
        }
        pos = data_end + 4;
    }
    if w < 2 || h < 2 || bit_depth != 8 {
        return Err(format!("E5310: `{who}` PNG must be 8-bit and at least 2x2"));
    }
    let bpp: usize = match color_type {
        0 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => {
            return Err(format!(
                "E5310: `{who}` unsupported PNG color type {color_type} (use grayscale or RGB/RGBA)"
            ));
        }
    };
    if idat.len() < 6 {
        return Err(format!("E5310: `{who}` invalid PNG IDAT"));
    }
    let raw = inflate_zlib(&idat[2..idat.len() - 4])
        .map_err(|e| format!("E5310: `{who}` PNG inflate error: {e}"))?;
    let stride = (w as usize) * bpp;
    let expected = (h as usize) * (1 + stride);
    if raw.len() < expected {
        return Err(format!("E5310: `{who}` truncated PNG scanlines"));
    }
    let mut recon = vec![0u8; (h as usize) * stride];
    for y in 0..h as usize {
        let filt = raw[y * (1 + stride)];
        let row = &raw[y * (1 + stride) + 1..y * (1 + stride) + 1 + stride];
        let out_off = y * stride;
        for x in 0..stride {
            let a = if x >= bpp {
                recon[out_off + x - bpp]
            } else {
                0
            };
            let b = if y > 0 {
                recon[out_off - stride + x]
            } else {
                0
            };
            let c = if y > 0 && x >= bpp {
                recon[out_off - stride + x - bpp]
            } else {
                0
            };
            let v = match filt {
                0 => row[x],
                1 => row[x].wrapping_add(a),
                2 => row[x].wrapping_add(b),
                3 => row[x].wrapping_add(((a as u16 + b as u16) / 2) as u8),
                4 => row[x].wrapping_add(paeth(a, b, c)),
                _ => return Err(format!("E5310: `{who}` unknown PNG filter {filt}")),
            };
            recon[out_off + x] = v;
        }
    }
    let mut gray = Vec::with_capacity((w as usize) * (h as usize));
    for y in 0..h as usize {
        for x in 0..w as usize {
            let idx = (y * (w as usize) + x) * bpp;
            let luma = match bpp {
                1 | 2 => recon[idx],
                3 | 4 => {
                    ((recon[idx] as u32 * 77
                        + recon[idx + 1] as u32 * 150
                        + recon[idx + 2] as u32 * 29)
                        >> 8) as u8
                }
                _ => 0,
            };
            gray.push(luma);
        }
    }
    Ok((w, h, gray))
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let pa = (p - a as i32).abs();
    let pb = (p - b as i32).abs();
    let pc = (p - c as i32).abs();
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn inflate_zlib(data: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut br = BitReader { data, bit_pos: 0 };
    let mut out = Vec::new();
    loop {
        let bfinal = br.read_bits(1)?;
        let btype = br.read_bits(2)?;
        match btype {
            0 => {
                br.align_byte();
                let len = br.read_u16_le()?;
                let nlen = br.read_u16_le()?;
                if len ^ nlen != 0xFFFF {
                    return Err("bad stored block length");
                }
                for _ in 0..len {
                    out.push(br.read_byte()?);
                }
            }
            1 => {
                let (lit, dist) = fixed_trees();
                decode_huffman_block(&mut br, &lit, &dist, &mut out)?;
            }
            2 => {
                let (lit, dist) = dynamic_trees(&mut br)?;
                decode_huffman_block(&mut br, &lit, &dist, &mut out)?;
            }
            _ => return Err("reserved deflate block type"),
        }
        if bfinal == 1 {
            break;
        }
    }
    Ok(out)
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn read_bits(&mut self, n: usize) -> Result<u32, &'static str> {
        let mut val = 0u32;
        for i in 0..n {
            let byte_idx = self.bit_pos >> 3;
            if byte_idx >= self.data.len() {
                return Err("unexpected EOF in deflate stream");
            }
            let bit = (self.data[byte_idx] >> (self.bit_pos & 7)) & 1;
            val |= (bit as u32) << i;
            self.bit_pos += 1;
        }
        Ok(val)
    }

    fn align_byte(&mut self) {
        self.bit_pos = (self.bit_pos + 7) & !7;
    }

    fn read_byte(&mut self) -> Result<u8, &'static str> {
        let idx = self.bit_pos >> 3;
        if idx >= self.data.len() {
            return Err("unexpected EOF");
        }
        self.bit_pos += 8;
        Ok(self.data[idx])
    }

    fn read_u16_le(&mut self) -> Result<u16, &'static str> {
        let lo = self.read_byte()? as u16;
        let hi = self.read_byte()? as u16;
        Ok(lo | (hi << 8))
    }
}

struct HuffTree {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl HuffTree {
    fn from_lengths(lengths: &[u8]) -> Result<Self, &'static str> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            if l as usize > 15 {
                return Err("huffman code too long");
            }
            if l > 0 {
                counts[l as usize] += 1;
            }
        }
        let mut offs = [0u16; 16];
        let mut total = 0u16;
        for bits in 1..=15 {
            offs[bits] = total;
            total += counts[bits];
        }
        let mut symbols = vec![0u16; total as usize];
        for (sym, &l) in lengths.iter().enumerate() {
            if l > 0 {
                let idx = offs[l as usize] as usize;
                offs[l as usize] += 1;
                symbols[idx] = sym as u16;
            }
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, &'static str> {
        let mut code = 0i32;
        let mut first = 0i32;
        let mut index = 0i32;
        for len in 1..=15 {
            code |= br.read_bits(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return Ok(self.symbols[(index + (code - first)) as usize]);
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        Err("invalid huffman code")
    }
}

fn fixed_trees() -> (HuffTree, HuffTree) {
    let mut lit = [0u8; 288];
    for i in 0..=143 {
        lit[i] = 8;
    }
    for i in 144..=255 {
        lit[i] = 9;
    }
    for i in 256..=279 {
        lit[i] = 7;
    }
    for i in 280..=287 {
        lit[i] = 8;
    }
    let dist = [5u8; 32];
    (
        HuffTree::from_lengths(&lit).unwrap(),
        HuffTree::from_lengths(&dist).unwrap(),
    )
}

fn dynamic_trees(br: &mut BitReader<'_>) -> Result<(HuffTree, HuffTree), &'static str> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let hlit = br.read_bits(5)? as usize + 257;
    let hdist = br.read_bits(5)? as usize + 1;
    let hclen = br.read_bits(4)? as usize + 4;
    let mut clens = [0u8; 19];
    for i in 0..hclen {
        clens[ORDER[i]] = br.read_bits(3)? as u8;
    }
    let ctree = HuffTree::from_lengths(&clens)?;
    let mut lengths = Vec::with_capacity(hlit + hdist);
    while lengths.len() < hlit + hdist {
        let sym = ctree.decode(br)?;
        match sym {
            0..=15 => lengths.push(sym as u8),
            16 => {
                let prev = *lengths.last().ok_or("bad repeat")?;
                let rep = 3 + br.read_bits(2)? as usize;
                lengths.resize(lengths.len() + rep, prev);
            }
            17 => {
                let rep = 3 + br.read_bits(3)? as usize;
                lengths.resize(lengths.len() + rep, 0);
            }
            18 => {
                let rep = 11 + br.read_bits(7)? as usize;
                lengths.resize(lengths.len() + rep, 0);
            }
            _ => return Err("bad code length symbol"),
        }
    }
    Ok((
        HuffTree::from_lengths(&lengths[..hlit])?,
        HuffTree::from_lengths(&lengths[hlit..hlit + hdist])?,
    ))
}

fn decode_huffman_block(
    br: &mut BitReader<'_>,
    lit: &HuffTree,
    dist: &HuffTree,
    out: &mut Vec<u8>,
) -> Result<(), &'static str> {
    const LBASE: [usize; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEXT: [usize; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DBASE: [usize; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DEXT: [usize; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    loop {
        let sym = lit.decode(br)?;
        if sym < 256 {
            out.push(sym as u8);
        } else if sym == 256 {
            break;
        } else {
            let li = (sym - 257) as usize;
            if li >= 29 {
                return Err("bad length symbol");
            }
            let len = LBASE[li] + br.read_bits(LEXT[li])? as usize;
            let di = dist.decode(br)? as usize;
            if di >= 30 {
                return Err("bad distance symbol");
            }
            let d = DBASE[di] + br.read_bits(DEXT[di])? as usize;
            if d > out.len() {
                return Err("bad back-reference distance");
            }
            for _ in 0..len {
                let b = out[out.len() - d];
                out.push(b);
            }
        }
    }
    Ok(())
}
