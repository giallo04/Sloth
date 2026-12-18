// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Evaluator AST -> IR deduplicata con BLAKE3 per Sloth v1.2 (M-08 / M-20).

mod color_space;
#[cfg(test)]
mod color_test;
mod core_fns;
mod deform_fns;
pub mod features;
mod hull3;
pub mod kernel_factory;
mod mesh_fn;
mod mesh_io;
mod path_fns;
pub mod shape2_fns;
mod solid_fns;
pub mod stdlib;
mod surface_fns;
#[cfg(test)]
mod sync_test;
pub mod value;
pub use kernel_factory::KernelFactory;
use serde::Serialize;
use sloth_diag::{Diagnostic, SourceFile};
use sloth_ir::{IrArena, IrArtifact, NodeId};
use sloth_resolve::builtins::{ENCLOSURE_EXPORTS, FASTENERS_EXPORTS, PRELUDE_BUILTINS};
use sloth_syntax::ast::*;
use sloth_units::{Dim, lookup_unit, to_canonical};
use std::collections::{BTreeMap, HashMap};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;
use std::time::{Duration, Instant};
use stdlib::{EvalArg, EvalContext, call_builtin};
pub use stdlib::{ProcessInfo, ProcessParams, ToleranceRecord};
pub use value::{BBoxVal, DimVal, FrameVal, PrintOrient, PrintSettings, SolidVal, UserFn, Value};

#[derive(Debug, Clone, Serialize)]
pub struct InspectionRecord {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ParamRecord {
    pub name: String,
    pub r#type: String,
    pub value: f64,
    pub default: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

#[derive(Debug, Clone)]
pub struct EvalOptions {
    pub set_overrides: HashMap<String, Value>,
    pub process: ProcessParams,
    pub max_loop_iterations: usize,
    pub max_steps: usize,
    pub timeout_ms: Option<u64>,
    pub kernel: KernelFactory,
    /// Cartella del file sorgente: base dei percorsi relativi di mesh.
    pub base_dir: Option<std::path::PathBuf>,
    pub max_triangles: usize,
    pub max_cells: usize,
}

impl Default for EvalOptions {
    fn default() -> Self {
        Self {
            set_overrides: HashMap::new(),
            process: ProcessParams::default(),
            max_loop_iterations: 2_000_000,
            max_steps: 20_000_000,
            timeout_ms: None,
            kernel: KernelFactory::default(),
            base_dir: None,
            max_triangles: 1_000_000,
            max_cells: 8_000_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    Part,
    Assembly,
    Plate,
}

#[derive(Debug, Clone)]
pub struct PlateEntry {
    pub name: String,
    pub node: NodeId,
    pub copies: u32,
    pub print: Option<PrintSettings>,
}

#[derive(Debug, Clone)]
pub struct ExportArtifact {
    pub kind: ExportKind,
    pub ir: IrArtifact,
    pub tolerances: Vec<ToleranceRecord>,
    pub print: Option<PrintSettings>,
    pub plate_entries: Vec<PlateEntry>,
}

#[derive(Debug, Clone)]
pub struct ArtifactTarget {
    pub index: usize,
    pub name: String,
    pub kind: ExportKind,
}

#[derive(Debug, Clone)]
pub struct GlobalEvalState {
    pub base_arena: IrArena,
    pub process_info: ProcessInfo,
    pub process_params: ProcessParams,
    pub global_scope: HashMap<Arc<str>, Value>,
    pub meta: BTreeMap<String, String>,
    pub params: Vec<ParamRecord>,
    pub assumptions: Vec<String>,
    pub inspections: Vec<InspectionRecord>,
    pub diagnostics: Vec<Diagnostic>,
    pub targets: Vec<ArtifactTarget>,
    pub steps_used: usize,
}

pub struct SingleArtifactOutput {
    pub arena: IrArena,
    pub kernel: Box<dyn sloth_kernel::GeometryKernel>,
    pub artifact: Option<ExportArtifact>,
    pub inspections: Vec<InspectionRecord>,
    pub diagnostics: Vec<Diagnostic>,
    pub steps_used: usize,
}

pub struct EvalOutput {
    pub process_info: ProcessInfo,
    pub process_params: ProcessParams,
    pub arena: IrArena,
    pub kernel: Box<dyn sloth_kernel::GeometryKernel>,
    pub artifacts: Vec<ExportArtifact>,
    pub meta: BTreeMap<String, String>,
    pub params: Vec<ParamRecord>,
    pub assumptions: Vec<String>,
    pub inspections: Vec<InspectionRecord>,
    pub diagnostics: Vec<Diagnostic>,
    pub steps_used: usize,
}

fn new_base_evaluator<'a>(file: &'a SourceFile, opts: &'a EvalOptions) -> Evaluator<'a> {
    let deadline = opts
        .timeout_ms
        .map(|ms| Instant::now() + Duration::from_millis(ms));
    let mut ev = Evaluator {
        f: file,
        opts,
        arena: IrArena::new(),
        kernel: opts.kernel.create(),
        scopes: vec![HashMap::with_capacity(128)],
        artifacts: Vec::new(),
        meta: BTreeMap::new(),
        params: Vec::new(),
        assumptions: Vec::new(),
        inspections: Vec::new(),
        tolerances: Vec::new(),
        field_anchors: std::collections::BTreeMap::new(),
        diags: Vec::new(),
        steps: 0,
        deadline,
        process: opts.process,
        process_info: ProcessInfo::default(),
        active_print: None,
        soft_k: None,
    };

    for &b in PRELUDE_BUILTINS {
        let v = match b {
            "PI" => Value::Num(PI),
            "TAU" => Value::Num(TAU),
            _ => Value::Builtin(b),
        };
        ev.define(b, v);
    }
    for &b in FASTENERS_EXPORTS.iter().chain(ENCLOSURE_EXPORTS.iter()) {
        ev.define(b, Value::Builtin(b));
    }
    ev
}

/// Valuta lo scope globale (`meta`, `process`, `param`, `const`, `fn`, `TopStmt`)
/// e raccoglie l'elenco deterministico degli artefatti esportabili (`part`, `assembly`, `plate`).
pub fn evaluate_globals(file: &SourceFile, module: &Module, opts: &EvalOptions) -> GlobalEvalState {
    let mut ev = new_base_evaluator(file, opts);
    let targets = ev.eval_globals_only(module);
    let global_scope = ev.scopes.into_iter().next().unwrap_or_default();

    GlobalEvalState {
        base_arena: ev.arena,
        process_info: ev.process_info,
        process_params: ev.process,
        global_scope,
        meta: ev.meta,
        params: ev.params,
        assumptions: ev.assumptions,
        inspections: ev.inspections,
        diagnostics: ev.diags,
        targets,
        steps_used: ev.steps,
    }
}

/// Valuta un singolo artefatto (`part`, `assembly` o `plate`) in un contesto completamente
/// isolato (`IrArena` clonata dallo scope globale, `FallbackMeshKernel`, `steps`, `deadline`, `diagnostics` locali).
pub fn evaluate_artifact(
    file: &SourceFile,
    module: &Module,
    global: &GlobalEvalState,
    target: &ArtifactTarget,
    opts: &EvalOptions,
) -> SingleArtifactOutput {
    let deadline = opts
        .timeout_ms
        .map(|ms| Instant::now() + Duration::from_millis(ms));
    let mut ev = Evaluator {
        f: file,
        opts,
        arena: global.base_arena.clone(),
        kernel: opts.kernel.create(),
        scopes: vec![global.global_scope.clone()],
        artifacts: Vec::new(),
        meta: BTreeMap::new(),
        params: Vec::new(),
        assumptions: Vec::new(),
        inspections: Vec::new(),
        tolerances: Vec::new(),
        field_anchors: std::collections::BTreeMap::new(),
        diags: Vec::new(),
        steps: 0,
        deadline,
        process: global.process_params,
        process_info: global.process_info.clone(),
        active_print: None,
        soft_k: None,
    };

    let artifact = ev.eval_single_item(module, target);

    SingleArtifactOutput {
        arena: ev.arena,
        kernel: ev.kernel,
        artifact,
        inspections: ev.inspections,
        diagnostics: ev.diags,
        steps_used: ev.steps,
    }
}

pub fn evaluate(file: &SourceFile, module: &Module, opts: &EvalOptions) -> EvalOutput {
    let mut ev = new_base_evaluator(file, opts);
    ev.eval_module(module);

    EvalOutput {
        arena: ev.arena,
        kernel: ev.kernel,
        artifacts: ev.artifacts,
        meta: ev.meta,
        params: ev.params,
        assumptions: ev.assumptions,
        inspections: ev.inspections,
        diagnostics: ev.diags,
        steps_used: ev.steps,
        process_info: ev.process_info,
        process_params: ev.process,
    }
}

struct Evaluator<'a> {
    field_anchors: std::collections::BTreeMap<
        sloth_ir::NodeId,
        std::collections::BTreeMap<String, crate::value::FrameVal>,
    >,
    soft_k: Option<f64>,
    f: &'a SourceFile,
    opts: &'a EvalOptions,
    arena: IrArena,
    kernel: Box<dyn sloth_kernel::GeometryKernel>,
    scopes: Vec<HashMap<Arc<str>, Value>>,
    artifacts: Vec<ExportArtifact>,
    meta: BTreeMap<String, String>,
    params: Vec<ParamRecord>,
    assumptions: Vec<String>,
    inspections: Vec<InspectionRecord>,
    tolerances: Vec<ToleranceRecord>,
    diags: Vec<Diagnostic>,
    steps: usize,
    deadline: Option<Instant>,
    process: ProcessParams,
    process_info: ProcessInfo,
    active_print: Option<PrintSettings>,
}

impl<'a> Evaluator<'a> {
    fn diag_span(&self, s: Span) -> sloth_diag::Span {
        self.f.span(s.start as u32, s.end as u32)
    }

    fn err(&mut self, code: &str, msg: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)));
    }

    fn warn(&mut self, code: &str, msg: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)));
    }

    fn info(&mut self, code: &str, msg: impl Into<String>, span: Span) {
        self.diags
            .push(Diagnostic::new(code, msg, self.diag_span(span)));
    }

    #[inline]
    fn tick(&mut self, span: Span) -> Result<(), ()> {
        self.steps += 1;
        if self.steps > self.opts.max_steps {
            self.err(
                "E9001",
                "maximum evaluation steps (`max_steps`) exceeded",
                span,
            );
            return Err(());
        }
        if (self.steps & 1023) == 0
            && let Some(dl) = self.deadline
            && Instant::now() >= dl
        {
            self.err("E9004", "evaluation timeout (`timeout_ms`) exceeded", span);
            return Err(());
        }
        Ok(())
    }

    #[inline]
    fn push_scope(&mut self) {
        self.scopes.push(HashMap::with_capacity(4));
    }

    #[inline]
    fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    #[inline]
    fn define(&mut self, name: impl Into<Arc<str>>, val: Value) {
        if let Some(top) = self.scopes.last_mut() {
            top.insert(name.into(), val);
        }
    }

    #[inline]
    fn lookup(&self, name: &str) -> Option<Value> {
        for sc in self.scopes.iter().rev() {
            if let Some(v) = sc.get(name) {
                return Some(v.clone());
            }
        }
        None
    }

    fn eval_globals_only(&mut self, module: &Module) -> Vec<ArtifactTarget> {
        let mut targets = Vec::new();
        for (index, item) in module.items.iter().enumerate() {
            match &item.kind {
                ItemKind::Fn {
                    name, params, body, ..
                } => {
                    let f = Arc::new(UserFn {
                        name: name.name.clone(),
                        params: params.clone(),
                        body: body.clone(),
                        is_part: false,
                        captured: None,
                    });
                    self.define(name.name.as_str(), Value::Fn(f));
                }
                ItemKind::Part { name, params, body } => {
                    let f = Arc::new(UserFn {
                        name: name.name.clone(),
                        params: params.clone(),
                        body: body.clone(),
                        is_part: true,
                        captured: None,
                    });
                    self.define(name.name.as_str(), Value::Fn(f));
                    targets.push(ArtifactTarget {
                        index,
                        name: name.name.clone(),
                        kind: ExportKind::Part,
                    });
                }
                ItemKind::Assembly { name, .. } => {
                    targets.push(ArtifactTarget {
                        index,
                        name: name.name.clone(),
                        kind: ExportKind::Assembly,
                    });
                }
                ItemKind::Plate { name, .. } => {
                    targets.push(ArtifactTarget {
                        index,
                        name: name.name.clone(),
                        kind: ExportKind::Plate,
                    });
                }
                _ => {}
            }
        }

        self.eval_process_blocks(module);

        for item in &module.items {
            match &item.kind {
                ItemKind::Meta { fields } => {
                    for (k, v) in fields {
                        if let Ok(val) = self.eval_expr(v) {
                            self.meta.insert(k.name.clone(), val.to_string());
                        }
                    }
                }
                ItemKind::Param {
                    name,
                    ty,
                    default,
                    range,
                } => {
                    let Ok(def_val) = self.eval_expr(default) else {
                        continue;
                    };
                    let val = if let Some(ov) = self.opts.set_overrides.get(&name.name) {
                        ov.clone()
                    } else {
                        def_val.clone()
                    };

                    let mut range_pair = None;
                    if let Some(r) = range
                        && let ExprKind::Range { start, end, .. } = &r.expr.kind
                        && let (Ok(sv), Ok(ev)) = (self.eval_expr(start), self.eval_expr(end))
                        && let (Some(lo), Some(hi)) = (sv.as_f64(), ev.as_f64())
                    {
                        range_pair = Some([lo, hi]);
                        if let Some(cur_num) = val.as_f64()
                            && (cur_num < lo - 1e-9 || cur_num > hi + 1e-9)
                        {
                            self.err(
                                "E5402",
                                format!(
                                    "parameter `{}` value {cur_num} out of range [{lo}, {hi}]",
                                    name.name
                                ),
                                item.span,
                            );
                        }
                    }

                    if let (Some(v_num), Some(d_num)) = (val.as_f64(), def_val.as_f64()) {
                        let doc = item
                            .docs
                            .as_ref()
                            .map(|d| d.lines.join(" ").trim().to_string());
                        let ty_name = match &ty.kind {
                            TypeKind::Named(n) => n.clone(),
                            _ => "Value".to_string(),
                        };
                        self.params.push(ParamRecord {
                            name: name.name.clone(),
                            r#type: ty_name,
                            value: v_num,
                            default: d_num,
                            range: range_pair,
                            doc,
                        });
                    }
                    self.define(name.name.as_str(), val);
                }
                ItemKind::Const { name, value, .. } => {
                    if let Ok(val) = self.eval_expr(value) {
                        self.define(name.name.as_str(), val);
                    }
                }
                ItemKind::TopStmt(stmt) => {
                    let _ = self.eval_stmt(stmt);
                }
                _ => {}
            }
        }

        for k in self.opts.set_overrides.keys() {
            if self.lookup(k).is_none() {
                self.err(
                    "E5404",
                    format!("`--set` specified unknown parameter `{k}`"),
                    Span::new(0, 0),
                );
            }
        }

        targets
    }

    fn eval_single_item(
        &mut self,
        module: &Module,
        target: &ArtifactTarget,
    ) -> Option<ExportArtifact> {
        let item = module.items.get(target.index)?;
        self.tolerances.clear();
        match &item.kind {
            ItemKind::Part { name, .. } => {
                let Some(Value::Fn(func)) = self.lookup(&name.name) else {
                    return None;
                };
                if let Ok(raw_val) = self.call_user_fn(&func, &[], item.span)
                    && let Ok(val) = self.coerce_field_to_solid(raw_val, item.span)
                    && let Some(solid) = val.as_solid()
                {
                    let ir = IrArtifact::from_arena(&name.name, &self.arena, solid.node);
                    Some(ExportArtifact {
                        kind: ExportKind::Part,
                        ir,
                        tolerances: std::mem::take(&mut self.tolerances),
                        print: solid.print.clone(),
                        plate_entries: Vec::new(),
                    })
                } else {
                    None
                }
            }
            ItemKind::Assembly { name, stmts } => {
                self.push_scope();
                let mut nodes = Vec::new();
                for s in stmts {
                    if let Ok(v) = self.eval_stmt(s)
                        && matches!(s.kind, StmtKind::Instance { .. })
                        && let Some(sol) = v.as_solid()
                    {
                        nodes.push(sol.node);
                    }
                }
                self.pop_scope();
                if nodes.is_empty() {
                    None
                } else {
                    let root = self.arena.union(nodes);
                    Some(ExportArtifact {
                        kind: ExportKind::Assembly,
                        ir: IrArtifact::from_arena(&name.name, &self.arena, root),
                        tolerances: std::mem::take(&mut self.tolerances),
                        print: None,
                        plate_entries: Vec::new(),
                    })
                }
            }
            ItemKind::Plate { name, stmts } => {
                self.push_scope();
                let mut nodes = Vec::new();
                let mut entries = Vec::new();
                for (idx, s) in stmts.iter().enumerate() {
                    if let StmtKind::Place { expr, copies } = &s.kind {
                        let val = match self.eval_expr(expr) {
                            Ok(v) => v,
                            Err(()) => continue,
                        };
                        let n_copies = if let Some(c_expr) = copies {
                            match self.eval_expr(c_expr) {
                                Ok(cv) => cv.as_i64().unwrap_or(1).max(1) as u32,
                                Err(()) => continue,
                            }
                        } else {
                            1
                        };
                        if let Some(sol) = val.as_solid() {
                            let label = match &expr.kind {
                                ExprKind::Call { callee, .. } => match &callee.kind {
                                    ExprKind::Ident(n) => n.clone(),
                                    _ => format!("item_{idx}"),
                                },
                                ExprKind::Ident(n) => n.clone(),
                                _ => format!("item_{idx}"),
                            };
                            nodes.push(sol.node);
                            entries.push(PlateEntry {
                                name: label,
                                node: sol.node,
                                copies: n_copies,
                                print: sol.print.clone(),
                            });
                        }
                    } else {
                        let _ = self.eval_stmt(s);
                    }
                }
                self.pop_scope();
                if entries.is_empty() {
                    None
                } else {
                    let root = self.arena.union(nodes);
                    Some(ExportArtifact {
                        kind: ExportKind::Plate,
                        ir: IrArtifact::from_arena(&name.name, &self.arena, root),
                        tolerances: std::mem::take(&mut self.tolerances),
                        print: None,
                        plate_entries: entries,
                    })
                }
            }
            _ => None,
        }
    }

    fn eval_module(&mut self, module: &Module) {
        let targets = self.eval_globals_only(module);
        for target in &targets {
            if let Some(art) = self.eval_single_item(module, target) {
                self.artifacts.push(art);
            }
        }
    }

    /// Testo di un campo: accetta `"petg"` oppure l'identificatore nudo `petg`.
    fn process_text(&mut self, e: &Expr) -> Option<String> {
        if let ExprKind::Ident(n) = &e.kind {
            return Some(n.clone());
        }
        match self.eval_expr(e) {
            Ok(Value::Str(s)) => Some(s),
            Ok(_) => {
                self.err("E5302", "process field expects a string", e.span);
                None
            }
            Err(()) => None,
        }
    }

    fn process_num(&mut self, e: &Expr) -> Option<f64> {
        match self.eval_expr(e) {
            Ok(v) => {
                let n = v.as_f64();
                if n.is_none() {
                    self.err("E5302", "process field expects a number", e.span);
                }
                n
            }
            Err(()) => None,
        }
    }

    fn eval_process_blocks(&mut self, module: &Module) {
        for item in &module.items {
            let ItemKind::Process { fields } = &item.kind else {
                continue;
            };
            // 1) il materiale seleziona il profilo base
            if let Some((_, e)) = fields.iter().find(|(k, _)| k.name == "material")
                && let Some(raw) = self.process_text(e)
            {
                let key = raw.to_ascii_lowercase();
                if let Some(p) = ProcessParams::for_material(&key) {
                    self.process = p;
                    self.process_info.material = key;
                } else {
                    self.warn(
                        "W5301",
                        format!("unknown material `{raw}`, falling back to `pla`"),
                        e.span,
                    );
                    self.process = ProcessParams::default();
                    self.process_info.material = "pla".to_string();
                }
            }
            // 2) gli altri campi sovrascrivono il profilo
            for (k, e) in fields {
                match k.name.as_str() {
                    "material" => {}
                    "printer" => {
                        if let Some(s) = self.process_text(e) {
                            if !KNOWN_PRINTERS.contains(&s.as_str()) {
                                self.warn(
                                    "W5301",
                                    format!(
                                        "unknown printer `{s}`, falling back to a 256 mm cube build volume"
                                    ),
                                    e.span,
                                );
                            }
                            self.process_info.printer = s;
                        }
                    }
                    "quality" => {
                        if let Some(s) = self.process_text(e) {
                            self.process_info.quality = s;
                        }
                    }
                    "nozzle" => {
                        if let Some(v) = self.process_num(e) {
                            self.process_info.nozzle = v;
                        }
                    }
                    "layer" => {
                        if let Some(v) = self.process_num(e) {
                            self.process_info.layer = v;
                        }
                    }
                    "density" => {
                        if let Some(v) = self.process_num(e) {
                            self.process.density_g_cm3 = v;
                        }
                    }
                    "hole_comp" => {
                        if let Some(v) = self.process_num(e) {
                            self.process.hole_comp = v;
                        }
                    }
                    "capability" => {
                        if let Some(v) = self.process_num(e) {
                            self.process.capability = v;
                        }
                    }
                    "sag" => {
                        if let Some(v) = self.process_num(e) {
                            self.process.sag = v;
                        }
                    }
                    "plate_gap" => {
                        if let Some(v) = self.process_num(e) {
                            self.process_info.plate_gap = v;
                        }
                    }
                    "build_volume" => {
                        if let Ok(Value::Vec3(bv, _)) = self.eval_expr(e) {
                            self.process_info.build_volume = Some(bv);
                        }
                    }
                    "overhang" => {
                        if let Some(v) = self.process_num(e) {
                            self.process_info.overhang_deg = Some(v.to_degrees());
                        }
                    }
                    "max_bridge" => {
                        if let Some(v) = self.process_num(e) {
                            self.process_info.max_bridge = Some(v);
                        }
                    }
                    "min_wall" => {
                        if let Some(v) = self.process_num(e) {
                            self.process_info.min_wall = Some(v);
                        }
                    }
                    "max_colors" => {
                        if let Some(v) = self.process_num(e) {
                            if v >= 1.0 && v.fract() == 0.0 && v <= f64::from(u32::MAX) {
                                self.process_info.max_colors = Some(v as u32);
                            } else {
                                self.err("E5302", "`max_colors` expects an integer >= 1", e.span);
                            }
                        }
                    }
                    "supports" => {
                        if let Some(s) = self.process_text(e) {
                            self.process_info.supports_forbid = s == "forbid";
                        }
                    }
                    "bodies" => {
                        if let Some(s) = self.process_text(e) {
                            self.process_info.bodies_single = s != "multiple";
                        }
                    }
                    other => {
                        self.warn(
                            "W5301",
                            format!("unknown `process` field `{other}` ignored"),
                            k.span,
                        );
                    }
                }
            }
        }
    }

    fn eval_block(&mut self, block: &Block) -> Result<Value, ()> {
        self.push_scope();
        for stmt in &block.stmts {
            if self.eval_stmt(stmt).is_err() {
                self.pop_scope();
                return Err(());
            }
        }
        let res = if let Some(tail) = &block.tail {
            self.eval_expr(tail)
        } else {
            Ok(Value::Unit)
        };
        self.pop_scope();
        res
    }

    fn eval_stmt(&mut self, stmt: &Stmt) -> Result<Value, ()> {
        self.tick(stmt.span)?;
        match &stmt.kind {
            StmtKind::Let { name, value, .. } => {
                let val = self.eval_expr(value)?;
                self.define(name.name.as_str(), val);
                Ok(Value::Unit)
            }
            StmtKind::Assert { cond, msg } => {
                let c = self.eval_expr(cond)?;
                if c.as_bool() == Some(false) {
                    let m = self.eval_expr(msg)?;
                    self.err("E5201", format!("assertion failed: {m}"), stmt.span);
                    return Err(());
                }
                Ok(Value::Unit)
            }
            StmtKind::Expect { cond, msg } => {
                let c = self.eval_expr(cond)?;
                if c.as_bool() == Some(false) {
                    let m = self.eval_expr(msg)?;
                    self.warn("W5201", format!("expectation failed: {m}"), stmt.span);
                }
                Ok(Value::Unit)
            }
            StmtKind::Assume { text } => {
                let t = self.eval_expr(text)?;
                let s = t.to_string();
                self.assumptions.push(s.clone());
                self.info("I5001", format!("assumption: {s}"), stmt.span);
                Ok(Value::Unit)
            }
            StmtKind::Inspect { label, value } => {
                let l = self.eval_expr(label)?.to_string();
                let v = self.eval_expr(value)?.to_string();
                self.inspections
                    .push(InspectionRecord { label: l, value: v });
                Ok(Value::Unit)
            }
            StmtKind::Print { fields } => {
                let mut ps = PrintSettings::default();
                for (k, v) in fields {
                    match k.name.as_str() {
                        "orient" => {
                            if let ExprKind::Ident(id) = &v.kind {
                                match id.as_str() {
                                    "auto" => ps.orient = PrintOrient::Auto,
                                    "as-modeled" => ps.orient = PrintOrient::AsModeled,
                                    _ => self.err(
                                        "E4013",
                                        format!("invalid `orient` value `{id}`"),
                                        v.span,
                                    ),
                                }
                            } else {
                                match self.eval_expr(v)? {
                                    Value::Str(s) if s == "auto" => ps.orient = PrintOrient::Auto,
                                    Value::Str(s) if s == "as-modeled" => {
                                        ps.orient = PrintOrient::AsModeled
                                    }
                                    Value::Vec3(vec, _) => ps.orient = PrintOrient::Up(vec),
                                    _ => self.err(
                                        "E4010",
                                        "`orient` expects `\"as-modeled\"`, `\"auto\"`, or `Vec3`",
                                        v.span,
                                    ),
                                }
                            }
                        }
                        "supports" => {
                            if let Some(s) = self.process_text(v) {
                                match s.as_str() {
                                    "forbid" => ps.supports_forbid = Some(true),
                                    "allow" => ps.supports_forbid = Some(false),
                                    _ => self.err(
                                        "E4013",
                                        format!("invalid `supports` value `{s}`"),
                                        v.span,
                                    ),
                                }
                            }
                        }
                        "bodies" => {
                            if let Some(s) = self.process_text(v) {
                                match s.as_str() {
                                    "single" => ps.bodies_single = Some(true),
                                    "multiple" => ps.bodies_single = Some(false),
                                    _ => self.err(
                                        "E4013",
                                        format!("invalid `bodies` value `{s}`"),
                                        v.span,
                                    ),
                                }
                            }
                        }
                        "material" => {
                            if let Some(s) = self.process_text(v) {
                                ps.material = Some(s);
                            }
                        }
                        "layer" => {
                            if let Some(n) = self.process_num(v) {
                                ps.layer = Some(n);
                            }
                        }
                        "min_wall" => {
                            if let Some(n) = self.process_num(v) {
                                ps.min_wall = Some(n);
                            }
                        }
                        "overhang" => {
                            if let Some(n) = self.process_num(v) {
                                ps.overhang_deg = Some(n.to_degrees());
                            }
                        }
                        "max_bridge" => {
                            if let Some(n) = self.process_num(v) {
                                ps.max_bridge = Some(n);
                            }
                        }
                        "max_colors" => {
                            if let Some(n) = self.process_num(v) {
                                if n >= 1.0 && n.fract() == 0.0 && n <= f64::from(u32::MAX) {
                                    ps.max_colors = Some(n as u32);
                                } else {
                                    self.err(
                                        "E5302",
                                        "`max_colors` expects an integer >= 1",
                                        v.span,
                                    );
                                }
                            }
                        }
                        other => {
                            self.warn(
                                "W5301",
                                format!("unknown `print` field `{other}` ignored"),
                                k.span,
                            );
                        }
                    }
                }
                self.active_print = Some(ps);
                Ok(Value::Unit)
            }
            StmtKind::Instance { name, expr } => {
                let val = self.eval_expr(expr)?;
                self.define(name.name.as_str(), val.clone());
                Ok(val)
            }
            StmtKind::Place { expr, copies } => {
                let val = self.eval_expr(expr)?;
                if let Some(c) = copies {
                    let _ = self.eval_expr(c)?;
                }
                Ok(val)
            }
        }
    }

    /// Uguaglianza fra scrutinatore e letterale di un pattern (M-61e).
    fn pat_eq(a: &Value, b: &Value) -> bool {
        match (a, b) {
            (Value::Int(x), Value::Int(y)) => x == y,
            (Value::Num(x), Value::Num(y)) => x == y,
            (Value::Int(x), Value::Num(y)) | (Value::Num(y), Value::Int(x)) => (*x as f64) == *y,
            (Value::Qty { value: x, dim: d1 }, Value::Qty { value: y, dim: d2 }) => {
                d1 == d2 && (x - y).abs() <= 1e-9 * (1.0 + x.abs().max(y.abs()))
            }
            (Value::Str(x), Value::Str(y)) => x == y,
            (Value::Bool(x), Value::Bool(y)) => x == y,
            _ => false,
        }
    }

    fn eval_expr(&mut self, expr: &Expr) -> Result<Value, ()> {
        self.tick(expr.span)?;
        match &expr.kind {
            ExprKind::Int(i) => Ok(Value::Int(*i)),
            ExprKind::Num(n) => Ok(Value::Num(*n)),
            ExprKind::Quantity { value, unit } => {
                let Some(u) = lookup_unit(unit) else {
                    self.err("E1004", format!("unknown unit `{unit}`"), expr.span);
                    return Err(());
                };
                Ok(Value::from_dim(to_canonical(*value, u), u.dim))
            }
            ExprKind::Bool(b) => Ok(Value::Bool(*b)),
            ExprKind::Str(s) => Ok(Value::Str(s.clone())),
            // `sloth_lower::sugar` lo riscrive in `hex(...)` prima della valutazione.
            ExprKind::Error | ExprKind::ColorLit(_) | ExprKind::Table(_) | ExprKind::Sym { .. } => {
                Err(())
            }
            ExprKind::Ident(name) => self.lookup(name).ok_or_else(|| {
                self.err("E3001", format!("undefined name `{name}`"), expr.span);
            }),
            ExprKind::Match { scrutinee, arms } => {
                let sv = self.eval_expr(scrutinee)?;
                for arm in arms {
                    for p in &arm.pats {
                        let bind: Option<Option<String>> = match &p.kind {
                            sloth_syntax::ast::PatternKind::Wild => Some(None),
                            sloth_syntax::ast::PatternKind::Bind(id) => Some(Some(id.name.clone())),
                            sloth_syntax::ast::PatternKind::Lit(e) => {
                                let lv = self.eval_expr(e)?;
                                if Self::pat_eq(&sv, &lv) {
                                    Some(None)
                                } else {
                                    None
                                }
                            }
                        };
                        let Some(bind) = bind else { continue };
                        self.scopes.push(Default::default());
                        if let Some(n) = &bind {
                            self.scopes
                                .last_mut()
                                .unwrap()
                                .insert(Arc::from(n.as_str()), sv.clone());
                        }
                        let guard_ok: Result<bool, ()> = match &arm.guard {
                            None => Ok(true),
                            Some(g) => match self.eval_expr(g) {
                                Ok(Value::Bool(b)) => Ok(b),
                                Ok(_) => {
                                    self.err("E4010", "match guard must be a boolean", g.span);
                                    Err(())
                                }
                                Err(()) => Err(()),
                            },
                        };
                        let res = match guard_ok {
                            Ok(true) => Some(self.eval_expr(&arm.body)),
                            Ok(false) => None,
                            Err(()) => Some(Err(())),
                        };
                        self.scopes.pop();
                        if let Some(r) = res {
                            return r;
                        }
                    }
                }
                self.err(
                    "E4010",
                    "no `match` arm matched the value: add a final `_` arm",
                    expr.span,
                );
                Err(())
            }
            ExprKind::Lambda { params, body } => {
                let mut cap: HashMap<Arc<str>, Value> = HashMap::new();
                for sc in self.scopes.iter().skip(1) {
                    for (k, v) in sc {
                        cap.insert(k.clone(), v.clone());
                    }
                }
                let blk = Block {
                    stmts: Vec::new(),
                    tail: Some(body.clone()),
                    span: body.span,
                };
                Ok(Value::Fn(Arc::new(UserFn {
                    name: "<lambda>".to_string(),
                    params: params.clone(),
                    body: blk,
                    is_part: false,
                    captured: Some(Arc::new(cap)),
                })))
            }
            ExprKind::Path(segs) => {
                let Some(first) = segs.first() else {
                    return Err(());
                };
                let mut cur = self.lookup(&first.name).ok_or_else(|| {
                    self.err(
                        "E3001",
                        format!("undefined name `{}`", first.name),
                        first.span,
                    );
                })?;
                for seg in &segs[1..] {
                    cur = self.access_field(cur, &seg.name, seg.span)?;
                }
                Ok(cur)
            }
            ExprKind::List(elems) => {
                let mut out = Vec::with_capacity(elems.len());
                for e in elems {
                    out.push(self.eval_expr(e)?);
                }
                if (out.len() == 2 || out.len() == 3) && out.iter().all(|v| v.as_f64().is_some()) {
                    if out.len() == 2 {
                        return Ok(Value::Vec2(
                            [out[0].as_f64().unwrap(), out[1].as_f64().unwrap()],
                            crate::value::literal_dim(&out),
                        ));
                    } else {
                        return Ok(Value::Vec3(
                            [
                                out[0].as_f64().unwrap(),
                                out[1].as_f64().unwrap(),
                                out[2].as_f64().unwrap(),
                            ],
                            crate::value::literal_dim(&out),
                        ));
                    }
                }
                Ok(Value::List(out))
            }
            ExprKind::Record(entries) => {
                let mut map = BTreeMap::new();
                for (k, v) in entries {
                    map.insert(k.name.clone(), self.eval_expr(v)?);
                }
                Ok(Value::Record(map))
            }
            ExprKind::RecordUpdate { base, fields } => {
                let b = self.eval_expr(base)?;
                let Value::Record(mut map) = b else {
                    self.err(
                        "E4014",
                        "cannot spread a non-record value in `{ ..base }`",
                        base.span,
                    );
                    return Err(());
                };
                for (k, v) in fields {
                    map.insert(k.name.clone(), self.eval_expr(v)?);
                }
                Ok(Value::Record(map))
            }
            ExprKind::Unary { op, expr: inner } => {
                let v = self.eval_expr(inner)?;
                match op {
                    UnaryOp::Neg => match v {
                        Value::Int(i) => Ok(Value::Int(-i)),
                        Value::Num(n) => Ok(Value::Num(-n)),
                        Value::Qty { value, dim } => Ok(Value::Qty { value: -value, dim }),
                        Value::Vec2([x, y], d) => Ok(Value::Vec2([-x, -y], d)),
                        Value::Vec3([x, y, z], d) => Ok(Value::Vec3([-x, -y, -z], d)),
                        _ => {
                            self.err("E4010", "cannot negate value", expr.span);
                            Err(())
                        }
                    },
                    UnaryOp::Not => match v {
                        Value::Bool(b) => Ok(Value::Bool(!b)),
                        _ => {
                            self.err("E4010", "cannot apply `!` to non-boolean", expr.span);
                            Err(())
                        }
                    },
                }
            }
            ExprKind::Binary { op, lhs, rhs } => self.eval_binary(*op, lhs, rhs, expr.span),
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let s = self.eval_expr(start)?.as_i64().ok_or_else(|| {
                    self.err("E4010", "range start must be Int", start.span);
                })?;
                let e = self.eval_expr(end)?.as_i64().ok_or_else(|| {
                    self.err("E4010", "range end must be Int", end.span);
                })?;
                let count = if *inclusive {
                    (e - s + 1).max(0)
                } else {
                    (e - s).max(0)
                } as usize;
                if count > self.opts.max_loop_iterations {
                    self.err("E9002", "maximum loop iterations exceeded", expr.span);
                    return Err(());
                }
                let items = if *inclusive {
                    (s..=e).map(Value::Int).collect()
                } else {
                    (s..e).map(Value::Int).collect()
                };
                Ok(Value::List(items))
            }
            ExprKind::Call { callee, args } => self.eval_call(callee, args, expr.span),
            ExprKind::Field { target, field } => {
                let tv = self.eval_expr(target)?;
                self.access_field(tv, &field.name, field.span)
            }
            ExprKind::Index { target, index } => {
                let tv = self.eval_expr(target)?;
                let iv = self.eval_expr(index)?.as_i64().ok_or_else(|| {
                    self.err("E4010", "index must be Int", index.span);
                })?;
                match tv {
                    Value::List(items) => {
                        if iv < 0 || (iv as usize) >= items.len() {
                            self.err("E5110", format!("index {iv} out of bounds"), expr.span);
                            return Err(());
                        }
                        Ok(items[iv as usize].clone())
                    }
                    Value::Vec2(v, d) => v
                        .get(iv as usize)
                        .map(|&val| Value::from_dim(val, d))
                        .ok_or_else(|| {
                            self.err("E5110", format!("Vec2 index {iv} out of bounds"), expr.span)
                        }),
                    Value::Vec3(v, d) => v
                        .get(iv as usize)
                        .map(|&val| Value::from_dim(val, d))
                        .ok_or_else(|| {
                            self.err("E5110", format!("Vec3 index {iv} out of bounds"), expr.span)
                        }),
                    _ => {
                        self.err("E4010", "cannot index non-list value", target.span);
                        Err(())
                    }
                }
            }
            ExprKind::If {
                cond,
                then_block,
                else_branch,
            } => {
                let cv = self.eval_expr(cond)?.as_bool().ok_or_else(|| {
                    self.err("E4010", "`if` condition must be Bool", cond.span);
                })?;
                if cv {
                    self.eval_block(then_block)
                } else if let Some(eb) = else_branch {
                    self.eval_expr(eb)
                } else {
                    Ok(Value::Unit)
                }
            }
            ExprKind::For {
                binds,
                filter,
                body,
            } => {
                let mut results = Vec::new();
                self.push_scope();
                let r = self.for_run(binds, 0, filter.as_deref(), body, &mut results);
                self.pop_scope();
                r?;
                Ok(Value::List(results))
            }
            ExprKind::Block(b) => self.eval_block(b),
            ExprKind::Soft { k, body } => {
                let kv = self.eval_expr(k)?.as_f64().ok_or_else(|| {
                    self.err("E4010", "expected Length for `soft(k)`", k.span);
                })?;
                if !(kv.is_finite() && kv > 0.0) {
                    self.err("E5332", "`soft(k)` radius must be finite and > 0", k.span);
                    return Err(());
                }
                let prev = self.soft_k;
                self.soft_k = Some(kv);
                let res = self.eval_block(body);
                self.soft_k = prev;
                res
            }
            ExprKind::Hard(body) => {
                let prev = self.soft_k;
                self.soft_k = None;
                let res = self.eval_block(body);
                self.soft_k = prev;
                res
            }
        }
    }

    /// Elementi su cui itera un legame di `for`: lista, intervallo o vettore.
    fn for_items(&mut self, iter: &Expr) -> Result<Vec<Value>, ()> {
        match self.eval_expr(iter)? {
            Value::List(l) => Ok(l),
            // Un percorso si itera sui suoi punti, in ordine (un percorso chiuso non ripete il primo).
            Value::Path(id) => match &self.arena.get(id).op {
                sloth_ir::IrOp::Path { dim, points, .. } => Ok(points
                    .iter()
                    .map(|p| {
                        if *dim == 2 {
                            Value::Vec2([p[0], p[1]], Dim::LENGTH)
                        } else {
                            Value::Vec3(*p, Dim::LENGTH)
                        }
                    })
                    .collect()),
                _ => {
                    self.err(
                        "E4010",
                        "`for` target must be a list, range or path",
                        iter.span,
                    );
                    Err(())
                }
            },
            Value::Vec2([x, y], d) => Ok(vec![Value::from_dim(x, d), Value::from_dim(y, d)]),
            Value::Vec3([x, y, z], d) => Ok(vec![
                Value::from_dim(x, d),
                Value::from_dim(y, d),
                Value::from_dim(z, d),
            ]),
            _ => {
                self.err("E4010", "`for` target must be a list or range", iter.span);
                Err(())
            }
        }
    }

    /// Esegue i legami di `for` dal `k`-esimo in poi (prodotto cartesiano, risultato piatto).
    /// Un legame può dipendere da quelli precedenti; `index, var in L` lega anche la posizione.
    fn for_run(
        &mut self,
        binds: &[sloth_syntax::ast::ForBind],
        k: usize,
        filter: Option<&Expr>,
        body: &Block,
        results: &mut Vec<Value>,
    ) -> Result<(), ()> {
        if k == binds.len() {
            if let Some(flt) = filter
                && !self.eval_expr(flt)?.as_bool().unwrap_or(false)
            {
                return Ok(());
            }
            results.push(self.eval_block(body)?);
            return Ok(());
        }
        let b = &binds[k];
        let items = self.for_items(&b.iter)?;
        let var: Arc<str> = Arc::from(b.var.name.as_str());
        let index: Option<Arc<str>> = b.index.as_ref().map(|i| Arc::from(i.name.as_str()));
        for (n, item) in items.into_iter().enumerate() {
            if let Some(ix) = &index {
                self.define(Arc::clone(ix), Value::Int(n as i64));
            }
            self.define(Arc::clone(&var), item);
            self.for_run(binds, k + 1, filter, body, results)?;
        }
        Ok(())
    }

    /// Valore chiamabile per `name` (M-51b): una variabile con nome di builtin non copre la funzione.
    fn lookup_callee(&self, name: &str) -> Option<Value> {
        match self.lookup(name) {
            Some(v @ (Value::Builtin(_) | Value::Fn(_))) => Some(v),
            _ => PRELUDE_BUILTINS
                .iter()
                .chain(FASTENERS_EXPORTS.iter())
                .chain(ENCLOSURE_EXPORTS.iter())
                .copied()
                .find(|b| *b == name && !matches!(*b, "PI" | "TAU"))
                .map(Value::Builtin),
        }
    }

    fn hof_err(&mut self, code: &str, msg: String, span: Span) -> Result<Value, ()> {
        self.err(code, msg, span);
        Err(())
    }

    /// Chiama un valore chiamabile (`Fn` o `Builtin`) con argomenti posizionali (M-61b).
    fn call_value(&mut self, f: &Value, args: Vec<Value>, span: Span) -> Result<Value, ()> {
        let eval_args: Vec<EvalArg> = args
            .into_iter()
            .map(|value| EvalArg { name: None, value })
            .collect();
        match f {
            Value::Fn(func) => self.call_user_fn(func, &eval_args, span),
            Value::Builtin(name) => {
                let mut ctx = EvalContext {
                    arena: &mut self.arena,
                    kernel: &mut *self.kernel,
                    process: &self.process,
                    tolerances: &mut self.tolerances,
                    base_dir: self.opts.base_dir.as_deref(),
                    max_triangles: self.opts.max_triangles,
                    max_cells: self.opts.max_cells,
                    field_anchors: &mut self.field_anchors,
                };
                call_builtin(name, &eval_args, &mut ctx).map_err(|msg| {
                    let (code, text) = split_error_code(&msg);
                    self.err(code, text, span);
                })
            }
            other => self.hof_err("E4010", format!("value `{other}` is not callable"), span),
        }
    }

    /// M-61b: `map(l, f)`, `filter(l, f)`, `fold(l, init, f)`. `f` e' una `fn`, un builtin oppure
    /// una stringa con il nome della funzione.
    fn eval_hof(&mut self, name: &'static str, args: &[EvalArg], span: Span) -> Result<Value, ()> {
        fn pick<'a>(args: &'a [EvalArg], pos: usize, key: &str) -> Option<&'a Value> {
            args.iter()
                .find(|a| a.name.as_deref() == Some(key))
                .or_else(|| args.iter().filter(|a| a.name.is_none()).nth(pos))
                .map(|a| &a.value)
        }
        let Some(l) = pick(args, 0, "l").cloned() else {
            return self.hof_err(
                "E5313",
                format!("missing required argument `l` in `{name}`"),
                span,
            );
        };
        let items: Vec<Value> = match &l {
            Value::List(v) => v.clone(),
            Value::Vec2(c, d) => c.iter().map(|x| Value::from_dim(*x, *d)).collect(),
            Value::Vec3(c, d) => c.iter().map(|x| Value::from_dim(*x, *d)).collect(),
            _ => {
                return self.hof_err(
                    "E5310",
                    format!("argument `l` of `{name}` must be a List"),
                    span,
                );
            }
        };
        if items.len() > self.opts.max_loop_iterations {
            return self.hof_err(
                "E9002",
                "maximum loop iterations exceeded".to_string(),
                span,
            );
        }
        let (init, f_pos) = if name == "fold" {
            let Some(init) = pick(args, 1, "init").cloned() else {
                return self.hof_err(
                    "E5313",
                    "missing required argument `init` in `fold`".to_string(),
                    span,
                );
            };
            (Some(init), 2)
        } else {
            (None, 1)
        };
        let Some(fv) = pick(args, f_pos, "f").cloned() else {
            return self.hof_err(
                "E5313",
                format!("missing required argument `f` in `{name}`"),
                span,
            );
        };
        let f = match fv {
            Value::Fn(_) | Value::Builtin(_) => fv,
            Value::Str(n) => match self.lookup_callee(&n) {
                Some(c) => c,
                None => {
                    return self.hof_err("E3002", format!("undefined function `{n}`"), span);
                }
            },
            other => {
                return self.hof_err("E4010", format!("value `{other}` is not callable"), span);
            }
        };
        match name {
            "map" => {
                let mut out = Vec::with_capacity(items.len());
                for it in items {
                    out.push(self.call_value(&f, vec![it], span)?);
                }
                Ok(Value::List(out))
            }
            "filter" => {
                let mut out = Vec::new();
                for it in items {
                    match self.call_value(&f, vec![it.clone()], span)? {
                        Value::Bool(true) => out.push(it),
                        Value::Bool(false) => {}
                        other => {
                            return self.hof_err(
                                "E4010",
                                format!("`filter` predicate must return Bool, got `{other}`"),
                                span,
                            );
                        }
                    }
                }
                Ok(Value::List(out))
            }
            _ => {
                let mut acc = init.unwrap_or(Value::Unit);
                for it in items {
                    acc = self.call_value(&f, vec![acc, it], span)?;
                }
                Ok(acc)
            }
        }
    }
    /// Costruisce un `EvalContext` temporaneo sui campi dell'interprete e riporta l'errore di un
    /// builtin come diagnostico.
    fn run_in_ctx<T>(
        &mut self,
        span: Span,
        run: impl FnOnce(&mut EvalContext<'_>) -> Result<T, String>,
    ) -> Result<T, ()> {
        let res = {
            let mut ctx = EvalContext {
                arena: &mut self.arena,
                kernel: &mut *self.kernel,
                process: &self.process,
                tolerances: &mut self.tolerances,
                base_dir: self.opts.base_dir.as_deref(),
                max_triangles: self.opts.max_triangles,
                max_cells: self.opts.max_cells,
                field_anchors: &mut self.field_anchors,
            };
            run(&mut ctx)
        };
        res.map_err(|msg| {
            let (code, text) = split_error_code(&msg);
            self.err(code, text, span);
        })
    }

    /// M-32: `warp(s, f, grid?, bounds?, quality?, cell?)`. Campiona la funzione utente `f`
    /// (`|p| Vec3`, `p` in mm) sui punti di un reticolo e passa all'IR solo gli spostamenti
    /// (nodo FFD): niente chiusure nell'IR, quindi determinismo e `Send`.
    fn eval_warp(&mut self, args: &[EvalArg], span: Span) -> Result<Value, ()> {
        if let Err(msg) = stdlib::enforce_bind("warp", args) {
            let (code, text) = split_error_code(&msg);
            self.err(code, text, span);
            return Err(());
        }
        let fv = args
            .iter()
            .find(|a| a.name.as_deref() == Some("f"))
            .or_else(|| args.iter().filter(|a| a.name.is_none()).nth(1))
            .map(|a| a.value.clone());
        let f = match fv {
            Some(v @ (Value::Fn(_) | Value::Builtin(_))) => v,
            Some(Value::Str(n)) => match self.lookup_callee(&n) {
                Some(c) => c,
                None => return self.hof_err("E3002", format!("undefined function `{n}`"), span),
            },
            Some(other) => {
                return self.hof_err("E4010", format!("value `{other}` is not callable"), span);
            }
            None => {
                return self.hof_err(
                    "E5313",
                    "missing required argument `f` in `warp`".to_string(),
                    span,
                );
            }
        };
        let lat = self.run_in_ctx(span, |ctx| deform_fns::warp_lattice(args, ctx))?;
        let total = lat.n.iter().map(|&c| c as usize).product::<usize>();
        if total > self.opts.max_loop_iterations {
            return self.hof_err(
                "E9002",
                "maximum loop iterations exceeded".to_string(),
                span,
            );
        }
        let mut offsets: Vec<[f64; 3]> = Vec::with_capacity(total);
        for ix in 0..lat.n[0] {
            for iy in 0..lat.n[1] {
                for iz in 0..lat.n[2] {
                    let p = [lat.coord(0, ix), lat.coord(1, iy), lat.coord(2, iz)];
                    let r = self.call_value(&f, vec![Value::Vec3(p, Dim::LENGTH)], span)?;
                    match deform_fns::offset_from_value(&r) {
                        Ok(o) => offsets.push(o),
                        Err(msg) => {
                            let (code, text) = split_error_code(&msg);
                            self.err(code, text, span);
                            return Err(());
                        }
                    }
                }
            }
        }
        self.run_in_ctx(span, |ctx| deform_fns::apply_ffd(args, ctx, &lat, offsets))
    }

    fn eval_call(&mut self, callee: &Expr, args: &[CallArg], span: Span) -> Result<Value, ()> {
        let mut eval_args = Vec::with_capacity(args.len() + 1);
        let callee_val = match &callee.kind {
            ExprKind::Ident(name) => self.lookup_callee(name).ok_or_else(|| {
                self.err("E3002", format!("undefined function `{name}`"), callee.span);
            })?,
            // UFCS: `x.f(a, b)` -> `f(x, a, b)`
            ExprKind::Field { target, field } => {
                let recv = self.eval_expr(target)?;
                eval_args.push(EvalArg {
                    name: None,
                    value: recv,
                });
                self.lookup_callee(&field.name).ok_or_else(|| {
                    self.err(
                        "E3002",
                        format!("undefined function `{}`", field.name),
                        field.span,
                    );
                })?
            }
            _ => self.eval_expr(callee)?,
        };

        for a in args {
            eval_args.push(EvalArg {
                name: a.name.as_ref().map(|i| i.name.clone()),
                value: self.eval_expr(&a.value)?,
            });
        }

        if let Value::Builtin(b) = &callee_val
            && matches!(*b, "map" | "filter" | "fold")
        {
            let b: &'static str = b;
            return self.eval_hof(b, &eval_args, span);
        }
        if matches!(&callee_val, Value::Builtin("warp")) {
            return self.eval_warp(&eval_args, span);
        }
        match callee_val {
            Value::Builtin(name) => {
                self.coerce_builtin_solid_args(name, &mut eval_args, span)?;
                let mut ctx = EvalContext {
                    arena: &mut self.arena,
                    kernel: &mut *self.kernel,
                    process: &self.process,
                    tolerances: &mut self.tolerances,
                    base_dir: self.opts.base_dir.as_deref(),
                    max_triangles: self.opts.max_triangles,
                    max_cells: self.opts.max_cells,
                    field_anchors: &mut self.field_anchors,
                };
                call_builtin(name, &eval_args, &mut ctx).map_err(|msg| {
                    let (code, text) = split_error_code(&msg);
                    self.err(code, text, span);
                })
            }
            Value::Fn(func) => self.call_user_fn(&func, &eval_args, span),
            other => {
                self.err(
                    "E4010",
                    format!("value `{other}` is not callable"),
                    callee.span,
                );
                Err(())
            }
        }
    }

    fn access_field(&mut self, target: Value, field: &str, span: Span) -> Result<Value, ()> {
        match target {
            Value::Record(fields) => fields.get(field).cloned().ok_or_else(|| {
                self.err("E4040", format!("unknown record field `{field}`"), span);
            }),
            Value::BBox(b) => match field {
                "min" => Ok(Value::Vec3(b.min, Dim::LENGTH)),
                "max" => Ok(Value::Vec3(b.max, Dim::LENGTH)),
                "size" => Ok(Value::Vec3(b.size, Dim::LENGTH)),
                "center" => Ok(Value::Vec3(b.center, Dim::LENGTH)),
                _ => {
                    self.err("E4040", format!("unknown BBox field `{field}`"), span);
                    Err(())
                }
            },
            Value::Dim(d) => match field {
                "nominal" => Ok(Value::Qty {
                    value: d.nominal,
                    dim: Dim::LENGTH,
                }),
                "plus" => Ok(Value::Qty {
                    value: d.plus,
                    dim: Dim::LENGTH,
                }),
                "minus" => Ok(Value::Qty {
                    value: d.minus,
                    dim: Dim::LENGTH,
                }),
                "lo" => Ok(Value::Qty {
                    value: d.lo(),
                    dim: Dim::LENGTH,
                }),
                "hi" => Ok(Value::Qty {
                    value: d.hi(),
                    dim: Dim::LENGTH,
                }),
                "target" => Ok(Value::Qty {
                    value: d.target(),
                    dim: Dim::LENGTH,
                }),
                _ => {
                    self.err("E4040", format!("unknown Dim field `{field}`"), span);
                    Err(())
                }
            },
            Value::Vec2([x, y], d) => match field {
                "x" => Ok(Value::from_dim(x, d)),
                "y" => Ok(Value::from_dim(y, d)),
                _ => {
                    self.err("E4040", format!("unknown Vec2 field `{field}`"), span);
                    Err(())
                }
            },
            Value::Vec3([x, y, z], d) => match field {
                "x" => Ok(Value::from_dim(x, d)),
                "y" => Ok(Value::from_dim(y, d)),
                "z" => Ok(Value::from_dim(z, d)),
                _ => {
                    self.err("E4040", format!("unknown Vec3 field `{field}`"), span);
                    Err(())
                }
            },
            _ => {
                self.err("E4040", format!("cannot access field `{field}`"), span);
                Err(())
            }
        }
    }

    /// Lega gli argomenti di una chiamata ai parametri di una `fn`/`part` dell'utente
    /// con le stesse regole dei builtin: il k-esimo posizionale va al k-esimo parametro
    /// (i nominati non contano), nome sconosciuto `E5311`, duplicato `E5312`,
    /// posizionali in eccesso `E5315`. Restituisce, per ogni parametro, l'indice dell'argomento.
    fn bind_user_args(
        fname: &str,
        params: &[&str],
        args: &[Option<&str>],
    ) -> Result<Vec<Option<usize>>, (&'static str, String)> {
        fn edit_distance(a: &str, b: &str) -> usize {
            let a: Vec<char> = a.chars().collect();
            let b: Vec<char> = b.chars().collect();
            let mut prev: Vec<usize> = (0..=b.len()).collect();
            for i in 1..=a.len() {
                let mut cur = vec![i; b.len() + 1];
                for j in 1..=b.len() {
                    let sub = prev[j - 1] + usize::from(a[i - 1] != b[j - 1]);
                    cur[j] = sub.min(prev[j] + 1).min(cur[j - 1] + 1);
                }
                prev = cur;
            }
            prev[b.len()]
        }

        let mut slots: Vec<Option<usize>> = vec![None; params.len()];
        for (i, a) in args.iter().enumerate() {
            let Some(name) = *a else { continue };
            let Some(idx) = params.iter().position(|p| *p == name) else {
                let hint = params
                    .iter()
                    .filter(|p| edit_distance(p, name) <= 2)
                    .min_by_key(|p| edit_distance(p, name));
                let mut msg = format!("unknown argument `{name}` in `{fname}`");
                if let Some(h) = hint {
                    msg.push_str(&format!(" (did you mean `{h}`?)"));
                }
                return Err(("E5311", msg));
            };
            if slots[idx].is_some() {
                return Err(("E5312", format!("duplicate argument `{name}` in `{fname}`")));
            }
            slots[idx] = Some(i);
        }
        let n_pos = args.iter().filter(|a| a.is_none()).count();
        let mut k = 0;
        for (i, a) in args.iter().enumerate() {
            if a.is_some() {
                continue;
            }
            if k >= params.len() {
                return Err((
                    "E5315",
                    format!(
                        "too many positional arguments in `{fname}` (max {}, got {n_pos})",
                        params.len()
                    ),
                ));
            }
            if slots[k].is_some() {
                return Err((
                    "E5312",
                    format!("duplicate argument `{}` in `{fname}`", params[k]),
                ));
            }
            slots[k] = Some(i);
            k += 1;
        }
        Ok(slots)
    }

    fn call_user_fn(&mut self, func: &UserFn, args: &[EvalArg], span: Span) -> Result<Value, ()> {
        let arg_names: Vec<Option<&str>> = args.iter().map(|a| a.name.as_deref()).collect();
        let param_names: Vec<&str> = func.params.iter().map(|p| p.name.name.as_str()).collect();
        let slots = match Self::bind_user_args(&func.name, &param_names, &arg_names) {
            Ok(s) => s,
            Err((code, msg)) => {
                self.err(code, msg, span);
                return Err(());
            }
        };
        let mut local_scope = HashMap::with_capacity(func.params.len());
        for (i, param) in func.params.iter().enumerate() {
            let bound = if let Some(ai) = slots[i] {
                args[ai].value.clone()
            } else if let Some(def_expr) = &param.default {
                self.eval_expr(def_expr)?
            } else {
                self.err(
                    "E5313",
                    format!(
                        "missing required argument `{}` in `{}`",
                        param.name.name, func.name
                    ),
                    span,
                );
                return Err(());
            };
            local_scope.insert(Arc::from(param.name.name.as_str()), bound);
        }
        let saved_print = self.active_print.take();
        let has_cap = if let Some(c) = &func.captured {
            self.scopes.push((**c).clone());
            true
        } else {
            false
        };
        self.scopes.push(local_scope);
        let mut res = self.eval_block(&func.body);
        self.pop_scope();
        if has_cap {
            self.pop_scope();
        }
        let fn_print = self.active_print.take();
        self.active_print = saved_print;
        if let (Ok(Value::Solid(s)), Some(p)) = (&mut res, fn_print) {
            s.print = Some(p);
        }
        res
    }

    /// Dimensione comune di due vettori: un operando adimensionale (p.es. `[0, 0]`) cede
    /// all'altro; due dimensioni diverse e non nulle sono un errore `E4001`.
    fn common_dim(&mut self, a: Dim, b: Dim, op: &str, span: Span) -> Result<Dim, ()> {
        if a == Dim::NUM {
            Ok(b)
        } else if b == Dim::NUM || a == b {
            Ok(a)
        } else {
            self.err("E4001", format!("incompatible dimensions for `{op}`"), span);
            Err(())
        }
    }

    fn coerce_field_to_solid(&mut self, v: Value, span: Span) -> Result<Value, ()> {
        let Value::Field(f) = v else {
            return Ok(v);
        };
        let mut ctx = EvalContext {
            arena: &mut self.arena,
            kernel: &mut *self.kernel,
            process: &self.process,
            tolerances: &mut self.tolerances,
            base_dir: self.opts.base_dir.as_deref(),
            max_triangles: self.opts.max_triangles,
            max_cells: self.opts.max_cells,
            field_anchors: &mut self.field_anchors,
        };
        crate::stdlib::resolve_field_solid(&mut ctx, f, None, None).map_err(|msg| {
            self.err("E5332", msg, span);
        })
    }

    /// Converte in `Solid` gli argomenti `Field` solo dove nessuna firma del builtin li accetta.
    ///
    /// Un nome può avere più firme (`move` ne ha una per `Solid`/`Field` e una per `Shape2`):
    /// se una qualsiasi accetta `Field` o `Any` in quella posizione, il campo resta un campo,
    /// altrimenti `field_sphere(...).move(...)` diventerebbe un `Solid` (D-49, regressione).
    fn coerce_builtin_solid_args(
        &mut self,
        name: &str,
        eval_args: &mut [EvalArg],
        span: Span,
    ) -> Result<(), ()> {
        let sigs: Vec<&'static sloth_builtins::Sig> = sloth_builtins::find_all(name).collect();
        if sigs.is_empty() {
            return Ok(());
        }
        for (idx, arg) in eval_args.iter_mut().enumerate() {
            if !matches!(arg.value, Value::Field(_)) {
                continue;
            }
            let kinds: Vec<sloth_builtins::Kind> = sigs
                .iter()
                .filter_map(|sig| {
                    let params = sig.params?;
                    let p = match &arg.name {
                        Some(n) => params.iter().find(|p| p.name == n.as_str()),
                        None => params.iter().find(|p| p.pos == Some(idx)),
                    };
                    p.map(|p| p.kind)
                })
                .collect();
            let takes_field = kinds
                .iter()
                .any(|k| matches!(k, sloth_builtins::Kind::Field | sloth_builtins::Kind::Any));
            let takes_solid = kinds
                .iter()
                .any(|k| matches!(k, sloth_builtins::Kind::Solid));
            if takes_solid && !takes_field {
                let old = std::mem::replace(&mut arg.value, Value::Bool(false));
                arg.value = self.coerce_field_to_solid(old, span)?;
            }
        }
        Ok(())
    }

    fn eval_soft_solid_bool(
        &mut self,
        a: sloth_ir::NodeId,
        b: sloth_ir::NodeId,
        k: f64,
        is_union: bool,
        span: Span,
    ) -> Result<Value, ()> {
        let fa = self.arena.field_from_solid(a).map_err(|e| {
            self.err("E5332", e, span);
        })?;
        let fb = self.arena.field_from_solid(b).map_err(|e| {
            self.err("E5332", e, span);
        })?;
        let u = if is_union {
            self.arena.field_smooth_union(fa, fb, k)
        } else {
            self.arena.field_smooth_bool(fa, fb, k, 1)
        }
        .map_err(|e| {
            self.err("E5332", e, span);
        })?;
        let mut ctx = EvalContext {
            arena: &mut self.arena,
            kernel: &mut *self.kernel,
            process: &self.process,
            tolerances: &mut self.tolerances,
            base_dir: self.opts.base_dir.as_deref(),
            max_triangles: self.opts.max_triangles,
            max_cells: self.opts.max_cells,
            field_anchors: &mut self.field_anchors,
        };
        crate::stdlib::resolve_field_solid(&mut ctx, u, None, None).map_err(|msg| {
            self.err("E5332", msg, span);
        })
    }

    fn eval_binary(
        &mut self,
        op: BinaryOp,
        lhs: &Expr,
        rhs: &Expr,
        span: Span,
    ) -> Result<Value, ()> {
        if matches!(op, BinaryOp::And | BinaryOp::Or) {
            let lv = self.eval_expr(lhs)?.as_bool().ok_or_else(|| {
                self.err("E4010", "expected Bool", lhs.span);
            })?;
            if op == BinaryOp::And && !lv {
                return Ok(Value::Bool(false));
            }
            if op == BinaryOp::Or && lv {
                return Ok(Value::Bool(true));
            }
            let rv = self.eval_expr(rhs)?.as_bool().ok_or_else(|| {
                self.err("E4010", "expected Bool", rhs.span);
            })?;
            return Ok(Value::Bool(rv));
        }

        let lv = self.eval_expr(lhs)?;
        let rv = self.eval_expr(rhs)?;

        match op {
            BinaryOp::Add => match (&lv, &rv) {
                (Value::Field(a), Value::Field(b)) => {
                    let res = if let Some(k) = self.soft_k {
                        self.arena.field_smooth_union(*a, *b, k)
                    } else {
                        self.arena.field_bool(*a, *b, 2)
                    };
                    match res {
                        Ok(id) => Ok(Value::Field(id)),
                        Err(e) => {
                            self.err("E5332", e, span);
                            Err(())
                        }
                    }
                }
                (Value::Solid(a), Value::Solid(b)) => {
                    if a.role != b.role {
                        self.err(
                            "E4201",
                            "cannot add `void` cutter to `body` solid (use `-`)",
                            span,
                        );
                        return Err(());
                    }
                    if let Some(k) = self.soft_k {
                        return self.eval_soft_solid_bool(a.node, b.node, k, true, span);
                    }
                    let node = self.arena.union(vec![a.node, b.node]);
                    Ok(Value::Solid(SolidVal {
                        node,
                        role: a.role,
                        anchors: BTreeMap::new(),
                        print: None,
                    }))
                }
                (Value::Solid(a), Value::Field(fb)) => {
                    let b_val = self.coerce_field_to_solid(Value::Field(*fb), span)?;
                    let b = b_val.as_solid().expect("coerced solid");
                    if let Some(k) = self.soft_k {
                        return self.eval_soft_solid_bool(a.node, b.node, k, true, span);
                    }
                    let node = self.arena.union(vec![a.node, b.node]);
                    Ok(Value::Solid(SolidVal {
                        node,
                        role: a.role,
                        anchors: BTreeMap::new(),
                        print: None,
                    }))
                }
                (Value::Field(fa), Value::Solid(b)) => {
                    let a_val = self.coerce_field_to_solid(Value::Field(*fa), span)?;
                    let a = a_val.as_solid().expect("coerced solid");
                    if let Some(k) = self.soft_k {
                        return self.eval_soft_solid_bool(a.node, b.node, k, true, span);
                    }
                    let node = self.arena.union(vec![a.node, b.node]);
                    Ok(Value::Solid(SolidVal {
                        node,
                        role: b.role,
                        anchors: BTreeMap::new(),
                        print: None,
                    }))
                }
                (Value::Shape2(a), Value::Shape2(b)) => {
                    Ok(Value::Shape2(self.arena.union2(vec![*a, *b])))
                }
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_add(*b))),
                (Value::Str(a), Value::Str(b)) => Ok(Value::Str(format!("{a}{b}"))),
                (Value::Vec2(a, da), Value::Vec2(b, db)) => {
                    let d = self.common_dim(*da, *db, "+", span)?;
                    Ok(Value::Vec2([a[0] + b[0], a[1] + b[1]], d))
                }
                (Value::Vec3(a, da), Value::Vec3(b, db)) => {
                    let d = self.common_dim(*da, *db, "+", span)?;
                    Ok(Value::Vec3([a[0] + b[0], a[1] + b[1], a[2] + b[2]], d))
                }
                (Value::List(a), Value::List(b)) => {
                    let mut out = Vec::with_capacity(a.len() + b.len());
                    out.extend(a.iter().cloned());
                    out.extend(b.iter().cloned());
                    Ok(Value::List(out))
                }
                _ => {
                    let (Some(a), Some(b)) = (lv.as_f64(), rv.as_f64()) else {
                        self.err("E4001", "invalid operands for `+`", span);
                        return Err(());
                    };
                    let d = lv.as_dim().unwrap_or(Dim::NUM);
                    if rv.as_dim().unwrap_or(Dim::NUM) != d {
                        self.err("E4001", "incompatible dimensions for `+`", span);
                        return Err(());
                    }
                    Ok(Value::from_dim(a + b, d))
                }
            },
            BinaryOp::Sub => match (&lv, &rv) {
                (Value::Field(a), Value::Field(b)) => {
                    let res = if let Some(k) = self.soft_k {
                        self.arena.field_smooth_bool(*a, *b, k, 1)
                    } else {
                        self.arena.field_bool(*a, *b, 1)
                    };
                    match res {
                        Ok(id) => Ok(Value::Field(id)),
                        Err(e) => {
                            self.err("E5332", e, span);
                            Err(())
                        }
                    }
                }
                (Value::Solid(a), Value::Solid(b)) => {
                    if let Some(k) = self.soft_k {
                        return self.eval_soft_solid_bool(a.node, b.node, k, false, span);
                    }
                    let node = self.arena.difference(a.node, vec![b.node]);
                    Ok(Value::Solid(SolidVal {
                        node,
                        role: a.role,
                        anchors: a.anchors.clone(),
                        print: None,
                    }))
                }
                (Value::Solid(a), Value::Field(fb)) => {
                    let b_val = self.coerce_field_to_solid(Value::Field(*fb), span)?;
                    let b = b_val.as_solid().expect("coerced solid");
                    if let Some(k) = self.soft_k {
                        return self.eval_soft_solid_bool(a.node, b.node, k, true, span);
                    }
                    let node = self.arena.union(vec![a.node, b.node]);
                    Ok(Value::Solid(SolidVal {
                        node,
                        role: a.role,
                        anchors: BTreeMap::new(),
                        print: None,
                    }))
                }
                (Value::Field(fa), Value::Solid(b)) => {
                    let a_val = self.coerce_field_to_solid(Value::Field(*fa), span)?;
                    let a = a_val.as_solid().expect("coerced solid");
                    if let Some(k) = self.soft_k {
                        return self.eval_soft_solid_bool(a.node, b.node, k, true, span);
                    }
                    let node = self.arena.union(vec![a.node, b.node]);
                    Ok(Value::Solid(SolidVal {
                        node,
                        role: b.role,
                        anchors: BTreeMap::new(),
                        print: None,
                    }))
                }
                (Value::Shape2(a), Value::Shape2(b)) => {
                    Ok(Value::Shape2(self.arena.difference2(*a, vec![*b])))
                }
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_sub(*b))),
                (Value::Vec2(a, da), Value::Vec2(b, db)) => {
                    let d = self.common_dim(*da, *db, "-", span)?;
                    Ok(Value::Vec2([a[0] - b[0], a[1] - b[1]], d))
                }
                (Value::Vec3(a, da), Value::Vec3(b, db)) => {
                    let d = self.common_dim(*da, *db, "-", span)?;
                    Ok(Value::Vec3([a[0] - b[0], a[1] - b[1], a[2] - b[2]], d))
                }
                _ => {
                    let (Some(a), Some(b)) = (lv.as_f64(), rv.as_f64()) else {
                        self.err("E4001", "invalid operands for `-`", span);
                        return Err(());
                    };
                    let d = lv.as_dim().unwrap_or(Dim::NUM);
                    if rv.as_dim().unwrap_or(Dim::NUM) != d {
                        self.err("E4001", "incompatible dimensions for `-`", span);
                        return Err(());
                    }
                    Ok(Value::from_dim(a - b, d))
                }
            },
            BinaryOp::Mul => match (&lv, &rv) {
                (Value::Int(a), Value::Int(b)) => Ok(Value::Int(a.wrapping_mul(*b))),
                (Value::Vec2(v, d), _) if rv.as_f64().is_some() => {
                    let k = rv.as_f64().unwrap();
                    let nd = d
                        .checked_mul(rv.as_dim().unwrap_or(Dim::NUM))
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::Vec2([v[0] * k, v[1] * k], nd))
                }
                (_, Value::Vec2(v, d)) if lv.as_f64().is_some() => {
                    let k = lv.as_f64().unwrap();
                    let nd = d
                        .checked_mul(lv.as_dim().unwrap_or(Dim::NUM))
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::Vec2([k * v[0], k * v[1]], nd))
                }
                (Value::Vec3(v, d), _) if rv.as_f64().is_some() => {
                    let k = rv.as_f64().unwrap();
                    let nd = d
                        .checked_mul(rv.as_dim().unwrap_or(Dim::NUM))
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::Vec3([v[0] * k, v[1] * k, v[2] * k], nd))
                }
                (_, Value::Vec3(v, d)) if lv.as_f64().is_some() => {
                    let k = lv.as_f64().unwrap();
                    let nd = d
                        .checked_mul(lv.as_dim().unwrap_or(Dim::NUM))
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::Vec3([k * v[0], k * v[1], k * v[2]], nd))
                }
                _ => {
                    let (Some(a), Some(b)) = (lv.as_f64(), rv.as_f64()) else {
                        self.err("E4001", "invalid operands for `*`", span);
                        return Err(());
                    };
                    let dim = lv
                        .as_dim()
                        .unwrap_or(Dim::NUM)
                        .checked_mul(rv.as_dim().unwrap_or(Dim::NUM))
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::from_dim(a * b, dim))
                }
            },
            BinaryOp::Div => match (&lv, &rv) {
                (Value::Vec2(v, d), _) if rv.as_f64().is_some() => {
                    let k = rv.as_f64().unwrap();
                    if k == 0.0 {
                        self.err("E5102", "division by zero", span);
                        return Err(());
                    }
                    let rd = rv.as_dim().unwrap_or(Dim::NUM);
                    let inv = Dim {
                        l: -rd.l,
                        a: -rd.a,
                        m: -rd.m,
                    };
                    let nd = d
                        .checked_mul(inv)
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::Vec2([v[0] / k, v[1] / k], nd))
                }
                (Value::Vec3(v, d), _) if rv.as_f64().is_some() => {
                    let k = rv.as_f64().unwrap();
                    if k == 0.0 {
                        self.err("E5102", "division by zero", span);
                        return Err(());
                    }
                    let rd = rv.as_dim().unwrap_or(Dim::NUM);
                    let inv = Dim {
                        l: -rd.l,
                        a: -rd.a,
                        m: -rd.m,
                    };
                    let nd = d
                        .checked_mul(inv)
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::Vec3([v[0] / k, v[1] / k, v[2] / k], nd))
                }
                _ => {
                    let (Some(a), Some(b)) = (lv.as_f64(), rv.as_f64()) else {
                        self.err("E4001", "invalid operands for `/`", span);
                        return Err(());
                    };
                    if b == 0.0 {
                        self.err("E5102", "division by zero", span);
                        return Err(());
                    }
                    let dim = lv
                        .as_dim()
                        .unwrap_or(Dim::NUM)
                        .checked_div(rv.as_dim().unwrap_or(Dim::NUM))
                        .map_err(|_| self.err("E4003", "dimension exponent out of range", span))?;
                    Ok(Value::from_dim(a / b, dim))
                }
            },
            BinaryOp::Rem => {
                let (Some(a), Some(b)) = (lv.as_f64(), rv.as_f64()) else {
                    self.err("E4001", "invalid operands for `%`", span);
                    return Err(());
                };
                if b == 0.0 {
                    self.err("E5102", "remainder by zero", span);
                    return Err(());
                }
                Ok(Value::from_dim(a % b, lv.as_dim().unwrap_or(Dim::NUM)))
            }
            BinaryOp::Eq | BinaryOp::NotEq => {
                let eq = match (&lv, &rv) {
                    (Value::Bool(a), Value::Bool(b)) => a == b,
                    (Value::Str(a), Value::Str(b)) => a == b,
                    _ => match (lv.as_f64(), rv.as_f64()) {
                        (Some(a), Some(b)) => {
                            (a - b).abs() <= 1e-9 * 1.0_f64.max(a.abs()).max(b.abs())
                        }
                        _ => false,
                    },
                };
                Ok(Value::Bool(if op == BinaryOp::Eq { eq } else { !eq }))
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                let (Some(a), Some(b)) = (lv.as_f64(), rv.as_f64()) else {
                    self.err("E4001", "cannot compare values", span);
                    return Err(());
                };
                let res = match op {
                    BinaryOp::Lt => a < b,
                    BinaryOp::Le => a <= b,
                    BinaryOp::Gt => a > b,
                    BinaryOp::Ge => a >= b,
                    _ => unreachable!(),
                };
                Ok(Value::Bool(res))
            }
            BinaryOp::And | BinaryOp::Or => unreachable!(),
        }
    }
}

/// Se `msg` inizia con `Exxxx: ` restituisce (codice, testo); altrimenti `E5310`.
fn split_error_code(msg: &str) -> (&str, &str) {
    let b = msg.as_bytes();
    if b.len() >= 7 && b[0] == b'E' && b[1..5].iter().all(u8::is_ascii_digit) && &b[5..7] == b": " {
        (&msg[..5], &msg[7..])
    } else {
        (classify_unprefixed(msg), msg)
    }
}

/// Codice per un errore di builtin senza prefisso `Exxxx: ` (provvisorio, vedi M-36):
/// `E5313` argomento mancante, `E5314` argomento non numerico o non valido, `E5310` altro.
fn classify_unprefixed(msg: &str) -> &'static str {
    if msg.starts_with("missing") {
        "E5313"
    } else if msg.starts_with("non-numeric") || msg.contains("invalid") {
        "E5314"
    } else {
        "E5310"
    }
}

/// Stampanti con volume di stampa noto (deve restare allineata a `build_volume` in
/// `sloth-core/src/dfam.rs`; lo verifica il test `every_known_printer_has_a_build_volume`).
pub const KNOWN_PRINTERS: &[&str] = &[
    "bambu-a1-mini",
    "bambu-a1",
    "bambu-p1p",
    "bambu-p1s",
    "bambu-p2s",
    "bambu-x1c",
    "bambu-x1e",
    "bambu-h2d",
    "bambu-h2c",
    "generic-256",
    "generic-220",
];

#[cfg(test)]
mod error_code_tests {
    use super::split_error_code;

    #[test]
    fn prefixed_code_is_kept() {
        assert_eq!(split_error_code("E4010: bad"), ("E4010", "bad"));
    }

    #[test]
    fn missing_argument_gets_e5313() {
        assert_eq!(split_error_code("missing `w` in `slot`").0, "E5313");
        assert_eq!(
            split_error_code("missing or invalid numeric argument `x`").0,
            "E5313"
        );
    }

    #[test]
    fn invalid_argument_gets_e5314() {
        assert_eq!(split_error_code("non-numeric `x`").0, "E5314");
        assert_eq!(split_error_code("invalid `fit` argument").0, "E5314");
    }

    #[test]
    fn other_errors_keep_e5310() {
        assert_eq!(split_error_code("box dimensions must be > 0").0, "E5310");
    }
}
