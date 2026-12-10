// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use sloth_diag::{Severity, SourceFile};
use sloth_eval::{EvalOptions, ExportArtifact, evaluate};
use sloth_syntax::parse;

pub struct EvalSourceOutput {
    pub solids: Vec<ExportArtifact>,
}

pub fn eval_source(src: &str) -> Result<EvalSourceOutput, String> {
    let sf = SourceFile::new("test.sloth", src);
    let parsed = parse(&sf);
    if parsed
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error)
    {
        return Err(format!("parse errors: {:?}", parsed.diagnostics));
    }

    let out = evaluate(&sf, &parsed.module, &EvalOptions::default());
    if out
        .diagnostics
        .iter()
        .any(|d| d.severity == Severity::Error)
    {
        return Err(format!("eval errors: {:?}", out.diagnostics));
    }

    Ok(EvalSourceOutput {
        solids: out.artifacts,
    })
}
