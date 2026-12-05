use forma_diag::{Severity, SourceFile};
use forma_eval::{EvalOptions, ExportArtifact, evaluate};
use forma_syntax::parse;

pub struct EvalSourceOutput {
    pub solids: Vec<ExportArtifact>,
}

pub fn eval_source(src: &str) -> Result<EvalSourceOutput, String> {
    let sf = SourceFile::new("test.forma", src);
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
