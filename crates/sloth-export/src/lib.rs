// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Esportazione STL binario e `report.json` deterministico per Sloth v1.2 (M-11).

pub mod font;
pub mod gltf;
pub mod obj;
pub mod ply;
pub mod report;
pub mod stl;
pub mod threemf;
pub mod zip;

pub use gltf::encode_glb;
pub use obj::{ObjFiles, encode_obj};
pub use ply::encode_ply;
pub use report::{
    BBoxReport, ColorStat, DfamReport, LimitsReport, OrientationReport, PartReport, ProcessReport,
    ProjectReport, color_stats,
};
pub use stl::{encode_stl_binary, write_stl_binary};
pub use threemf::{ExportPart, ExportPlacement, encode_3mf, encode_3mf_multi};
pub mod png;
pub mod preview;
