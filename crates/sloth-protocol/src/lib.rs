// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Tipi condivisi del protocollo JSON-RPC tra shell Tauri, worker `sloth-engine` e frontend TS.
//!
//! Tutti gli offset inviati verso il frontend sono convertiti da byte UTF-8 a unità UTF-16
//! (formato nativo di CodeMirror 6 e JavaScript).

use serde::{Deserialize, Serialize};
use sloth_diag::Diagnostic;
use std::collections::BTreeMap;

/// Richiesta JSON-RPC generica inviata al worker su stdin (una riga JSON).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WorkerRequest {
    pub id: u64,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

/// Risposta JSON-RPC generica restituita dal worker su stdout (una riga JSON).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WorkerResponse {
    pub id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<WorkerError>,
}

/// Errore JSON-RPC restituito dal worker.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct WorkerError {
    pub code: i32,
    pub message: String,
}

/// Evento di avanzamento emesso durante una `build`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuildProgressEvent {
    pub id: u64,
    pub rev: u64,
    pub part: String,
    pub index: usize,
    pub total: usize,
    pub elapsed_ms: f64,
}

/// Parametri per `check`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CheckParams {
    pub path: String,
    #[serde(default)]
    pub rev: u64,
    #[serde(default)]
    pub buffers: BTreeMap<String, String>,
    #[serde(default)]
    pub project_root: Option<String>,
    #[serde(default)]
    pub lang: Option<String>,
    #[serde(default)]
    pub deny_warnings: bool,
    #[serde(default)]
    pub apply_fixes: bool,
}

/// Esito di `check`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CheckResponse {
    pub rev: u64,
    pub diagnostics: Vec<Diagnostic>,
    pub fixed_source: Option<String>,
    pub errors: u32,
    pub warnings: u32,
    pub elapsed_ms: f64,
}

/// Opzioni di build serializzabili.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BuildOptionsDto {
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub set: BTreeMap<String, String>,
    #[serde(default)]
    pub only: Option<Vec<String>>,
    #[serde(default)]
    pub deny_warnings: bool,
    #[serde(default)]
    pub allow_open_mesh: bool,
    #[serde(default)]
    pub lenient: bool,
    #[serde(default)]
    pub jobs: Option<usize>,
    #[serde(default)]
    pub kernel: Option<String>,
    #[serde(default)]
    pub max_triangles: Option<usize>,
    #[serde(default)]
    pub max_cells: Option<usize>,
    #[serde(default)]
    pub dfam: BTreeMap<String, String>,
    #[serde(default)]
    pub exports: Vec<String>,
    #[serde(default)]
    pub lang: Option<String>,
}

/// Parametri per `build`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BuildParams {
    pub path: String,
    #[serde(default)]
    pub rev: u64,
    #[serde(default)]
    pub buffers: BTreeMap<String, String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub project_root: Option<String>,
    #[serde(default)]
    pub out_dir: Option<String>,
    #[serde(default)]
    pub options: BuildOptionsDto,
}

/// Informazioni su una parte generata (mesh passata su file, mai come array di vertici).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuiltPartInfo {
    pub name: String,
    pub glb_path: Option<String>,
    pub stl_path: Option<String>,
    pub triangles: usize,
    pub size_mm: [f64; 3],
    pub volume_mm3: f64,
    pub hash: String,
}

/// File esportato scritto su disco (STL, 3MF, OBJ, PLY, GLB, PNG, report.json).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ExportedFileInfo {
    pub file_name: String,
    pub path: String,
    pub bytes: usize,
    pub hash: String,
}

/// Tempi per fase di compilazione.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct BuildStatsDto {
    pub front_ms: f64,
    pub globals_ms: f64,
    pub parts_ms: f64,
    pub total_ms: f64,
}

/// Esito di `build`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuildResponse {
    pub rev: u64,
    pub parts: Vec<BuiltPartInfo>,
    pub files: Vec<ExportedFileInfo>,
    pub diagnostics: Vec<Diagnostic>,
    pub stats: BuildStatsDto,
    pub elapsed_ms: f64,
    pub wasm_compile_count: u64,
    pub wasm_warm: bool,
    pub errors: u32,
    pub warnings: u32,
    pub exit_code: u8,
}

/// Parametri per `format` / `migrate`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct SourceParams {
    pub path: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub lang: Option<String>,
}

/// Esito di `format` o `migrate`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TextTransformResponse {
    pub text: Option<String>,
    pub changed: bool,
    pub diagnostics: Vec<Diagnostic>,
}

/// Parametri per `tokens`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct TokensParams {
    pub path: String,
    #[serde(default)]
    pub source: String,
}

/// Esito di `tokens`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TokensResponse {
    pub total: usize,
    pub path: String,
}

/// Parametri per `calibrate`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CalibrateParams {
    #[serde(default)]
    pub printer: Option<String>,
}

/// Esito di `calibrate`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CalibrateResponse {
    pub source: String,
    pub printer: String,
}

/// Metadati di un parametro builtin derivati da `sloth-builtins`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuiltinParamMeta {
    pub name: String,
    pub kind: String,
    pub positional: Option<usize>,
    pub default: Option<String>,
}

/// Metadati di un builtin derivati da `sloth-builtins`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuiltinMeta {
    pub name: String,
    pub module: String,
    pub ret: String,
    pub params: Vec<BuiltinParamMeta>,
    pub signature: String,
}

/// Metadati di un'unità fisica derivati da `sloth-units`.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct UnitMeta {
    pub name: String,
    pub dim: String,
    pub factor: f64,
}

/// Metadati del linguaggio derivati interamente dal motore (nessuna duplicazione nel frontend).
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LanguageMetadata {
    pub keywords: Vec<String>,
    pub reserved: Vec<String>,
    pub builtins: Vec<BuiltinMeta>,
    pub units: Vec<UnitMeta>,
    pub option_schema: serde_json::Value,
}

/// Converte un offset in byte UTF-8 in un offset in unità UTF-16 sullo stesso sorgente.
/// Se `byte_offset` cade oltre la fine o dentro un carattere multi-byte, si ferma all'ultimo
/// confine UTF-8 valido.
pub fn utf8_to_utf16_offset(source: &str, byte_offset: u32) -> u32 {
    let target = (byte_offset as usize).min(source.len());
    let mut utf16 = 0u32;
    for (idx, ch) in source.char_indices() {
        if idx >= target {
            break;
        }
        utf16 += ch.len_utf16() as u32;
    }
    utf16
}

/// Converte gli offset di un diagnostico (span, labels, fixes/edits) da byte UTF-8 a unità UTF-16
/// usando il sorgente corrispondente. `sources` mappa il nome del file al suo testo normalizzato.
pub fn convert_diagnostic_offsets(
    diag: &mut Diagnostic,
    fallback_source: &str,
    sources: &BTreeMap<String, String>,
) {
    let src_for = |file: &str| -> &str {
        sources
            .get(file)
            .map(String::as_str)
            .unwrap_or(fallback_source)
    };

    let s = src_for(&diag.span.file);
    diag.span.start.offset = utf8_to_utf16_offset(s, diag.span.start.offset);
    diag.span.end.offset = utf8_to_utf16_offset(s, diag.span.end.offset);

    for label in &mut diag.labels {
        let ls = src_for(&label.span.file);
        label.span.start.offset = utf8_to_utf16_offset(ls, label.span.start.offset);
        label.span.end.offset = utf8_to_utf16_offset(ls, label.span.end.offset);
    }

    for fix in &mut diag.fixes {
        for edit in &mut fix.edits {
            let es = src_for(&edit.file);
            edit.start.offset = utf8_to_utf16_offset(es, edit.start.offset);
            edit.end.offset = utf8_to_utf16_offset(es, edit.end.offset);
        }
    }
}

/// Genera il modulo TypeScript corrispondente ai tipi del protocollo.
pub fn typescript_definitions() -> String {
    r#"// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana
//
// Generated from crates/sloth-protocol. Do not edit by hand.

export interface WorkerRequest {
  id: number;
  method: string;
  params: unknown;
}

export interface WorkerError {
  code: number;
  message: string;
}

export interface WorkerResponse<T = unknown> {
  id: number;
  result?: T;
  error?: WorkerError;
}

export interface BuildProgressEvent {
  id: number;
  rev: number;
  part: string;
  index: number;
  total: number;
  elapsed_ms: number;
}

export interface DiagPos {
  line: number;
  col: number;
  offset: number;
}

export interface DiagSpan {
  file: string;
  start: DiagPos;
  end: DiagPos;
}

export interface DiagLabel {
  span: DiagSpan;
  text: string;
}

export interface DiagEdit {
  file: string;
  start: { offset: number };
  end: { offset: number };
  replacement: string;
}

export interface DiagFix {
  description: string;
  applicability: 'machine' | 'suggestion';
  edits: DiagEdit[];
}

export interface Diagnostic {
  code: string;
  severity: 'error' | 'warning' | 'info';
  message: string;
  span: DiagSpan;
  labels: DiagLabel[];
  help: string;
  fixes: DiagFix[];
  data: unknown;
  stack: unknown[];
}

export interface CheckParams {
  path: string;
  rev: number;
  buffers?: Record<string, string>;
  project_root?: string | null;
  lang?: 'en' | 'it' | null;
  deny_warnings?: boolean;
  apply_fixes?: boolean;
}

export interface CheckResponse {
  rev: number;
  diagnostics: Diagnostic[];
  fixed_source: string | null;
  errors: number;
  warnings: number;
  elapsed_ms: number;
}

export interface BuildOptionsDto {
  dry_run?: boolean;
  set?: Record<string, string>;
  only?: string[] | null;
  deny_warnings?: boolean;
  allow_open_mesh?: boolean;
  lenient?: boolean;
  jobs?: number | null;
  kernel?: 'auto' | 'manifold' | null;
  max_triangles?: number | null;
  max_cells?: number | null;
  dfam?: Record<string, string>;
  exports?: string[];
  lang?: 'en' | 'it' | null;
}

export interface BuildParams {
  path: string;
  rev: number;
  buffers?: Record<string, string>;
  source?: string | null;
  project_root?: string | null;
  out_dir?: string | null;
  options?: BuildOptionsDto;
}

export interface BuiltPartInfo {
  name: string;
  glb_path: string | null;
  stl_path: string | null;
  triangles: number;
  size_mm: [number, number, number];
  volume_mm3: number;
  hash: string;
}

export interface ExportedFileInfo {
  file_name: string;
  path: string;
  bytes: number;
  hash: string;
}

export interface BuildStatsDto {
  front_ms: number;
  globals_ms: number;
  parts_ms: number;
  total_ms: number;
}

export interface BuildResponse {
  rev: number;
  parts: BuiltPartInfo[];
  files: ExportedFileInfo[];
  diagnostics: Diagnostic[];
  stats: BuildStatsDto;
  elapsed_ms: number;
  wasm_compile_count: number;
  wasm_warm: boolean;
  errors: number;
  warnings: number;
  exit_code: number;
}

export interface SourceParams {
  path: string;
  source: string;
  lang?: 'en' | 'it' | null;
}

export interface TextTransformResponse {
  text: string | null;
  changed: boolean;
  diagnostics: Diagnostic[];
}

export interface TokensParams {
  path: string;
  source: string;
}

export interface TokensResponse {
  total: number;
  path: string;
}

export interface CalibrateParams {
  printer?: string | null;
}

export interface CalibrateResponse {
  source: string;
  printer: string;
}

export interface BuiltinParamMeta {
  name: string;
  kind: string;
  positional: number | null;
  default: string | null;
}

export interface BuiltinMeta {
  name: string;
  module: string;
  ret: string;
  params: BuiltinParamMeta[];
  signature: string;
}

export interface UnitMeta {
  name: string;
  dim: string;
  factor: number;
}

export interface OptionField {
  key: string;
  label: string;
  help: string;
  type: 'bool' | 'enum' | 'number';
  default: boolean | string | number;
  values?: string[];
  min?: number;
  max?: number;
  unit?: string;
}

export interface OptionGroup {
  title: string;
  fields: OptionField[];
}

export interface LanguageMetadata {
  keywords: string[];
  reserved: string[];
  builtins: BuiltinMeta[];
  units: UnitMeta[];
  option_schema: { groups: OptionGroup[] };
}
"#
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_utf8_bytes_with_emoji_and_accents_to_utf16() {
        // "🦥" is 4 bytes in UTF-8 and 2 code units in UTF-16.
        // "é" is 2 bytes in UTF-8 and 1 code unit in UTF-16.
        let src = "// 🦥 café\nx";
        let x_utf8 = src.find('x').unwrap() as u32;
        let x_utf16 = src[..x_utf8 as usize].encode_utf16().count() as u32;
        assert_ne!(x_utf8, x_utf16);
        assert_eq!(utf8_to_utf16_offset(src, x_utf8), x_utf16);
        assert_eq!(utf8_to_utf16_offset(src, 0), 0);
        assert_eq!(
            utf8_to_utf16_offset(src, src.len() as u32),
            src.encode_utf16().count() as u32
        );
    }

    #[test]
    fn typescript_types_file_is_in_sync() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/studio/src/lib/protocol/types.ts");
        let expected = typescript_definitions();
        let actual = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            actual,
            expected,
            "Run TS generator or update {}",
            path.display()
        );
    }
}
