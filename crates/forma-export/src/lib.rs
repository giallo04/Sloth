//! Esportazione STL binario e `report.json` per Forma v1.2 (§13).

pub mod report;
pub mod stl;

pub use report::{BBoxReport, LimitsReport, PartReport, ProcessReport, ProjectReport};
pub use stl::{encode_stl_binary, write_stl_binary};
