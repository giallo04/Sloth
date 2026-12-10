// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Serializzazione STL binario deterministico conforme a Sloth v1.2 (§13.1).

use sloth_kernel::Mesh;
use std::io::{self, Write};

/// Scrive una mesh canonicalizzata in formato STL binario (§13.1):
/// - 80 byte header: `sloth <version> <Name>` padded con 0x00 (mai `solid`, nessun timestamp)
/// - `u32` LE conteggio triangoli
/// - 12 `f32` LE per triangolo (normale normalizzata in f32, v1, v2, v3) + `u16` = 0.
pub fn write_stl_binary<W: Write>(
    writer: &mut W,
    mesh: &Mesh,
    version: &str,
    part_name: &str,
) -> io::Result<()> {
    let mut header = [0u8; 80];
    let prefix = format!("sloth {version} {part_name}");
    let bytes = prefix.as_bytes();
    let copy_len = bytes.len().min(80);
    header[..copy_len].copy_from_slice(&bytes[..copy_len]);
    writer.write_all(&header)?;

    let tri_count = u32::try_from(mesh.triangles.len()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "mesh exceeds u32 triangle limit",
        )
    })?;
    writer.write_all(&tri_count.to_le_bytes())?;

    let mut buf = [0u8; 50];
    for &tri in &mesh.triangles {
        let v0 = mesh.vertices[tri[0] as usize];
        let v1 = mesh.vertices[tri[1] as usize];
        let v2 = mesh.vertices[tri[2] as usize];

        let p0 = [v0.x as f32, v0.y as f32, v0.z as f32];
        let p1 = [v1.x as f32, v1.y as f32, v1.z as f32];
        let p2 = [v2.x as f32, v2.y as f32, v2.z as f32];

        // Prodotto vettoriale in f32 e normalizzazione (§13.1)
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        let len = (nx * nx + ny * ny + nz * nz).sqrt();
        let n = if len > 0.0 {
            [nx / len, ny / len, nz / len]
        } else {
            [0.0, 0.0, 0.0]
        };

        let floats: [f32; 12] = [
            n[0], n[1], n[2], p0[0], p0[1], p0[2], p1[0], p1[1], p1[2], p2[0], p2[1], p2[2],
        ];
        for (i, &f) in floats.iter().enumerate() {
            let clean = if f == 0.0 { 0.0 } else { f };
            buf[i * 4..i * 4 + 4].copy_from_slice(&clean.to_le_bytes());
        }
        buf[48] = 0;
        buf[49] = 0;
        writer.write_all(&buf)?;
    }

    Ok(())
}

pub fn encode_stl_binary(mesh: &Mesh, version: &str, part_name: &str) -> io::Result<Vec<u8>> {
    let mut buf = Vec::with_capacity(84 + mesh.triangles.len() * 50);
    write_stl_binary(&mut buf, mesh, version, part_name)?;
    Ok(buf)
}
