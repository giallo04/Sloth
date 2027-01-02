// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

export type ParamKind = 'number' | 'bool' | 'string';

export interface ParamDef {
  name: string;
  kind: ParamKind;
  rawDefault: string;
  numericValue?: number;
  boolValue?: boolean;
  unit: string;
  description: string;
  min: number;
  max: number;
  step: number;
}

/** Suggests a safe slider range (0.25x..4x) handling zero and negative defaults (spec §7.3). */
export function suggestRange(value: number): { min: number; max: number; step: number } {
  if (value === 0) {
    return { min: -20, max: 20, step: 0.5 };
  }
  const abs = Math.abs(value);
  const min = value > 0 ? Number((abs * 0.25).toFixed(3)) : Number((-abs * 4).toFixed(3));
  const max = value > 0 ? Number((abs * 4).toFixed(3)) : Number((-abs * 0.25).toFixed(3));
  const span = max - min;
  const step = span <= 2 ? 0.05 : span <= 20 ? 0.25 : span <= 200 ? 1 : 2;
  return { min, max, step };
}

/** Parses top-level `param name [: Type] = value;` declarations from Sloth source. */
export function parseParams(source: string): ParamDef[] {
  const lines = source.replace(/\r\n/g, '\n').split('\n');
  const results: ParamDef[] = [];
  const re = /^\s*param\s+([A-Za-z_][A-Za-z0-9_]*)\s*(?::\s*[A-Za-z0-9_<>]+)?\s*=\s*([^;]+);/;

  for (let i = 0; i < lines.length; i += 1) {
    const m = lines[i].match(re);
    if (!m) continue;
    const name = m[1];
    const rawDefault = m[2].trim();

    let description = '';
    if (i > 0) {
      const prev = lines[i - 1].trim();
      if (prev.startsWith('//')) {
        description = prev.slice(2).trim();
      }
    }

    if (rawDefault === 'true' || rawDefault === 'false') {
      results.push({
        name,
        kind: 'bool',
        rawDefault,
        boolValue: rawDefault === 'true',
        unit: '',
        description,
        min: 0,
        max: 1,
        step: 1,
      });
      continue;
    }

    if (rawDefault.startsWith('"') && rawDefault.endsWith('"')) {
      results.push({
        name,
        kind: 'string',
        rawDefault: rawDefault.slice(1, -1),
        unit: '',
        description,
        min: 0,
        max: 1,
        step: 1,
      });
      continue;
    }

    const numMatch = rawDefault.match(/^(-?\d+(?:\.\d+)?)([a-zA-Z0-9]*)$/);
    if (numMatch) {
      const numericValue = Number(numMatch[1]);
      const unit = numMatch[2] ?? '';
      const range = suggestRange(numericValue);
      results.push({
        name,
        kind: 'number',
        rawDefault,
        numericValue,
        unit,
        description,
        ...range,
      });
    }
  }

  return results;
}

/** Builds `--set` override map for changed parameters without touching the source file. */
export function buildSetOverrides(
  params: readonly ParamDef[],
  values: Record<string, string | number | boolean>,
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const p of params) {
    if (!(p.name in values)) continue;
    const v = values[p.name];
    if (p.kind === 'bool') {
      if (Boolean(v) !== p.boolValue) {
        out[p.name] = String(Boolean(v));
      }
    } else if (p.kind === 'number') {
      const num = Number(v);
      if (Number.isFinite(num) && num !== p.numericValue) {
        out[p.name] = `${num}${p.unit}`;
      }
    } else if (String(v) !== p.rawDefault) {
      out[p.name] = `"${String(v)}"`;
    }
  }
  return out;
}

/** Rewrites a single `param` default value directly into the source string. */
export function writeParamToSource(source: string, param: ParamDef, formattedValue: string): string {
  const re = new RegExp(
    `(^\\s*param\\s+${param.name}\\s*(?::\\s*[A-Za-z0-9_<>]+)?\\s*=\\s*)([^;]+)(;)`,
    'm',
  );
  return source.replace(re, `$1${formattedValue}$3`);
}
