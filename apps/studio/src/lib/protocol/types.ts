// SPDX-License-Identifier: AGPL-3.0-only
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
