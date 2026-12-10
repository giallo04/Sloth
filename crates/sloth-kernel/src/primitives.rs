// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Generazione parametrica 2-manifold delle primitive base (M-07).

use crate::mesh::{Mesh, Vec3};
use std::f64::consts::{PI, TAU};

pub fn tessellate_box(x: f64, y: f64, z: f64, center: bool) -> Mesh {
    let (x0, x1) = if center {
        (-x * 0.5, x * 0.5)
    } else {
        (0.0, x)
    };
    let (y0, y1) = if center {
        (-y * 0.5, y * 0.5)
    } else {
        (0.0, y)
    };
    let (z0, z1) = if center {
        (-z * 0.5, z * 0.5)
    } else {
        (0.0, z)
    };

    let vertices = vec![
        Vec3::new(x0, y0, z0), // 0
        Vec3::new(x1, y0, z0), // 1
        Vec3::new(x1, y1, z0), // 2
        Vec3::new(x0, y1, z0), // 3
        Vec3::new(x0, y0, z1), // 4
        Vec3::new(x1, y0, z1), // 5
        Vec3::new(x1, y1, z1), // 6
        Vec3::new(x0, y1, z1), // 7
    ];

    // Winding antiorario guardando dall'esterno
    let triangles = vec![
        // Bottom (-Z)
        [0, 3, 2],
        [0, 2, 1],
        // Top (+Z)
        [4, 5, 6],
        [4, 6, 7],
        // Front (-Y)
        [0, 1, 5],
        [0, 5, 4],
        // Back (+Y)
        [2, 3, 7],
        [2, 7, 6],
        // Left (-X)
        [3, 0, 4],
        [3, 4, 7],
        // Right (+X)
        [1, 2, 6],
        [1, 6, 5],
    ];

    Mesh::new(vertices, triangles)
}

pub fn tessellate_cylinder(r_bottom: f64, r_top: f64, h: f64, segments: u32, center: bool) -> Mesh {
    let segs = segments.max(3);
    let (z0, z1) = if center {
        (-h * 0.5, h * 0.5)
    } else {
        (0.0, h)
    };
    let mut vertices = Vec::with_capacity((segs as usize) * 2 + 2);
    let mut triangles = Vec::new();

    for i in 0..segs {
        let theta = TAU * (i as f64) / (segs as f64);
        let (s, c) = theta.sin_cos();
        vertices.push(Vec3::new(r_bottom * c, r_bottom * s, z0));
    }
    for i in 0..segs {
        let theta = TAU * (i as f64) / (segs as f64);
        let (s, c) = theta.sin_cos();
        vertices.push(Vec3::new(r_top * c, r_top * s, z1));
    }

    let bot_center = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, z0));
    let top_center = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, z1));

    for i in 0..segs {
        let next = (i + 1) % segs;
        let b0 = i;
        let b1 = next;
        let t0 = segs + i;
        let t1 = segs + next;

        // Parete laterale
        if r_bottom > 1e-9 {
            triangles.push([b0, b1, t1]);
        }
        if r_top > 1e-9 {
            triangles.push([b0, t1, t0]);
        }
        // Tappo inferiore (-Z)
        if r_bottom > 1e-9 {
            triangles.push([bot_center, b1, b0]);
        }
        // Tappo superiore (+Z)
        if r_top > 1e-9 {
            triangles.push([top_center, t0, t1]);
        }
    }

    Mesh::new(vertices, triangles)
}

pub fn tessellate_sphere(r: f64, segments: u32) -> Mesh {
    let slices = segments.max(6);
    let stacks = (slices / 2).max(3);
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();

    let north = 0u32;
    vertices.push(Vec3::new(0.0, 0.0, r));

    for st in 1..stacks {
        let phi = PI * (st as f64) / (stacks as f64);
        let (sin_p, cos_p) = phi.sin_cos();
        for sl in 0..slices {
            let theta = TAU * (sl as f64) / (slices as f64);
            let (sin_t, cos_t) = theta.sin_cos();
            vertices.push(Vec3::new(r * sin_p * cos_t, r * sin_p * sin_t, r * cos_p));
        }
    }

    let south = vertices.len() as u32;
    vertices.push(Vec3::new(0.0, 0.0, -r));

    // Calotta superiore
    for sl in 0..slices {
        let next = (sl + 1) % slices;
        triangles.push([north, 1 + sl, 1 + next]);
    }

    // Fasce intermedie
    for st in 0..(stacks - 2) {
        let row0 = 1 + st * slices;
        let row1 = 1 + (st + 1) * slices;
        for sl in 0..slices {
            let next = (sl + 1) % slices;
            let a = row0 + sl;
            let b = row1 + sl;
            let c = row1 + next;
            let d = row0 + next;
            triangles.push([a, b, c]);
            triangles.push([a, c, d]);
        }
    }

    // Calotta inferiore
    let last_row = 1 + (stacks - 2) * slices;
    for sl in 0..slices {
        let next = (sl + 1) % slices;
        triangles.push([south, last_row + next, last_row + sl]);
    }

    Mesh::new(vertices, triangles)
}

pub fn tessellate_torus(major_r: f64, minor_r: f64, major_segs: u32, minor_segs: u32) -> Mesh {
    let maj = major_segs.max(6);
    let min = minor_segs.max(4);
    let mut vertices = Vec::with_capacity((maj * min) as usize);
    let mut triangles = Vec::with_capacity((maj * min * 2) as usize);

    for i in 0..maj {
        let u = TAU * (i as f64) / (maj as f64);
        let (su, cu) = u.sin_cos();
        for j in 0..min {
            let v = TAU * (j as f64) / (min as f64);
            let (sv, cv) = v.sin_cos();
            let rad = major_r + minor_r * cv;
            vertices.push(Vec3::new(rad * cu, rad * su, minor_r * sv));
        }
    }

    for i in 0..maj {
        let ni = (i + 1) % maj;
        for j in 0..min {
            let nj = (j + 1) % min;
            let a = i * min + j;
            let b = ni * min + j;
            let c = ni * min + nj;
            let d = i * min + nj;
            triangles.push([a, b, c]);
            triangles.push([a, c, d]);
        }
    }

    Mesh::new(vertices, triangles)
}
