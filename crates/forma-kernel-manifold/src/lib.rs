//! Backend `GeometryKernel` basato su Manifold (M-00), con fallback BSP per singola operazione.

mod wasm;

use forma_ir::{IrArena, IrHash, IrOp, NodeId};
use forma_kernel::bounds::{expand, unsupported_error, validate_primitive};
use forma_kernel::csg::{csg_difference_many, csg_hull, csg_intersection, csg_union_many};
use forma_kernel::primitives::{
    tessellate_box, tessellate_cylinder, tessellate_sphere, tessellate_torus,
};
use forma_kernel::{BoundsMemo, GeometryKernel, KernelError, KernelStats, Mesh};
use std::collections::HashMap;
use std::sync::Arc;
use wasm::{Handle, Op, Wasm};

/// Verifica che `manifold.wasm` si compili e si istanzi (da chiamare una volta all'avvio).
pub fn probe() -> Result<(), String> {
    Wasm::new().map(|_| ())
}

/// Valore di un nodo IR valutato.
#[derive(Clone)]
enum Slot {
    /// Handle Manifold (vive nello `Store` WASM di questo kernel).
    Solid(Handle),
    /// Mesh prodotta dal fallback BSP e non reimportabile in Manifold.
    Mesh(Arc<Mesh>),
}

enum Fail {
    Kernel(KernelError),
    Backend(String),
}

impl From<KernelError> for Fail {
    fn from(e: KernelError) -> Self {
        Fail::Kernel(e)
    }
}

pub struct ManifoldKernel {
    wasm: Wasm,
    slots: HashMap<IrHash, Slot>,
    meshes: HashMap<IrHash, Arc<Mesh>>,
    /// Regione per nodo (hash), applicata al risultato del nodo (M-39).
    paint: HashMap<IrHash, u32>,
    /// `originalID` Manifold -> regione (solo lookup, mai iterata).
    region_of_id: HashMap<u32, u32>,
    bounds: BoundsMemo,
    allow_fallback: bool,
    /// Ultimo errore del backend (anche quando assorbito dal fallback).
    pub last_error: Option<String>,
    /// Solo per i test: simula un errore di Manifold su trasformazioni e booleane.
    #[doc(hidden)]
    pub inject_failure: bool,
    pub cache_hits: u64,
    pub cache_misses: u64,
    manifold_ops: u64,
    fallback_ops: u64,
    conversions: u64,
    dropped_components: u64,
}

impl ManifoldKernel {
    /// Kernel con fallback BSP per singola operazione. Fallisce solo se `manifold.wasm`
    /// non si compila o non si istanzia.
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            wasm: Wasm::new()?,
            slots: HashMap::new(),
            meshes: HashMap::new(),
            paint: HashMap::new(),
            region_of_id: HashMap::new(),
            bounds: BoundsMemo::new(),
            allow_fallback: true,
            last_error: None,
            inject_failure: false,
            cache_hits: 0,
            cache_misses: 0,
            manifold_ops: 0,
            fallback_ops: 0,
            conversions: 0,
            dropped_components: 0,
        })
    }

    /// Abilita o disabilita il fallback BSP (disabilitato = modalità stretta).
    pub fn with_fallback(mut self, on: bool) -> Self {
        self.allow_fallback = on;
        self
    }

    /// Registra l'errore; in modalità stretta lo propaga, altrimenti autorizza il fallback.
    fn degrade(&mut self, e: String) -> Result<(), Fail> {
        self.last_error = Some(e.clone());
        if self.allow_fallback {
            Ok(())
        } else {
            Err(Fail::Backend(e))
        }
    }

    fn kerr(&mut self, f: Fail) -> KernelError {
        match f {
            Fail::Kernel(k) => k,
            Fail::Backend(e) => {
                self.last_error = Some(e.clone());
                KernelError::Backend(e)
            }
        }
    }

    /// Verifica lo `status` di Manifold dopo un'operazione (cancella l'handle se non valido).
    fn check(&mut self, h: Handle) -> Result<Handle, String> {
        match self.wasm.status(h) {
            Ok(0) => Ok(h),
            Ok(s) => {
                self.wasm.delete(h);
                Err(format!("ManifoldError={s}"))
            }
            Err(e) => Err(e),
        }
    }

    /// Riporta in Manifold una mesh prodotta dal BSP; se non è importabile resta una mesh.
    fn reimport(&mut self, mesh: Mesh) -> Slot {
        if mesh.is_empty() {
            return match self.wasm.empty() {
                Ok(h) => Slot::Solid(h),
                Err(_) => Slot::Mesh(Arc::new(mesh)),
            };
        }
        // Mesh colorata: Manifold la riceve solo se la regione e' uniforme (il C API non
        // permette di impostare i run in import); altrimenti resta nel mondo BSP.
        let region = if mesh.has_regions() {
            let first = mesh.regions[0];
            let uniform = mesh.regions.len() == mesh.triangles.len()
                && mesh.regions.iter().all(|&r| r == first);
            if !uniform {
                return Slot::Mesh(Arc::new(mesh));
            }
            first
        } else {
            0
        };
        self.conversions += 1;
        match self.wasm.import_mesh(&mesh) {
            Ok(h) => {
                if region != 0 {
                    match self.wasm.original_id(h) {
                        Ok(id) if id >= 0 => {
                            self.region_of_id.insert(id as u32, region);
                        }
                        _ => {
                            self.wasm.delete(h);
                            return Slot::Mesh(Arc::new(mesh));
                        }
                    }
                }
                Slot::Solid(h)
            }
            Err(e) => {
                self.last_error = Some(e);
                Slot::Mesh(Arc::new(mesh))
            }
        }
    }

    /// Operazione unaria solo-BSP (refine, smooth, simplify): mesh del figlio, operazione, reimport.
    fn bsp_unary<F>(&mut self, arena: &IrArena, child: NodeId, op: F) -> Result<Slot, Fail>
    where
        F: FnOnce(&mut Mesh) -> Result<(), KernelError>,
    {
        let child_hash = arena.get(child).hash;
        let slot = self.eval(arena, child)?;
        let m = self.mesh_for(child_hash, &slot).map_err(Fail::Backend)?;
        let mut m = (*m).clone();
        op(&mut m)?;
        self.fallback_ops += 1;
        Ok(self.reimport(m))
    }

    /// Operazione unaria di colorazione per triangolo (non richiede fallback BSP).
    fn paint_unary<F>(&mut self, arena: &IrArena, child: NodeId, op: F) -> Result<Slot, Fail>
    where
        F: FnOnce(&mut Mesh) -> Result<(), KernelError>,
    {
        let child_hash = arena.get(child).hash;
        let slot = self.eval(arena, child)?;
        let m = self.mesh_for(child_hash, &slot).map_err(Fail::Backend)?;
        let mut m = (*m).clone();
        op(&mut m)?;
        Ok(self.reimport(m))
    }

    /// Mesh di un nodo (in cache per `IrHash`).
    fn mesh_for(&mut self, hash: IrHash, slot: &Slot) -> Result<Arc<Mesh>, String> {
        if let Some(m) = self.meshes.get(&hash) {
            return Ok(Arc::clone(m));
        }
        let m = match slot {
            Slot::Mesh(m) => Arc::clone(m),
            Slot::Solid(h) => Arc::new(self.wasm.export_mesh(*h, &self.region_of_id)?),
        };
        self.meshes.insert(hash, Arc::clone(&m));
        Ok(m)
    }

    /// Operazione n-aria. Con mesh colorate (non importabili con i run) si importa la sola
    /// geometria in Manifold e i colori si riassegnano per triangolo sorgente piu' vicino;
    /// il BSP resta l'ultima risorsa.
    fn combine<M, F>(
        &mut self,
        arena: &IrArena,
        ids: &[NodeId],
        manifold: M,
        fallback: F,
    ) -> Result<Slot, Fail>
    where
        M: FnOnce(&mut Wasm, &[Handle]) -> Result<Handle, String>,
        F: FnOnce(&[Arc<Mesh>]) -> Mesh,
    {
        let mut slots = Vec::with_capacity(ids.len());
        for &id in ids {
            slots.push(self.eval(arena, id)?);
        }
        let mut manifold = Some(manifold);

        let any_colored_mesh = slots
            .iter()
            .any(|s| matches!(s, Slot::Mesh(m) if m.has_regions()));
        if any_colored_mesh && color_lookup_enabled() {
            if let Some(mf) = manifold.take() {
                let t0 = std::time::Instant::now();
                match self.combine_colored(arena, ids, &slots, mf) {
                    Ok(slot) => {
                        self.manifold_ops += 1;
                        prof_op("color-mf", ids.len(), 0, 0, t0);
                        return Ok(slot);
                    }
                    Err(e) => self.degrade(e)?,
                }
            }
        }

        let handles: Option<Vec<Handle>> = slots
            .iter()
            .map(|s| match s {
                Slot::Solid(h) => Some(*h),
                Slot::Mesh(_) => None,
            })
            .collect();

        if let Some(hs) = handles {
            if let Some(mf) = manifold.take() {
                let r = if self.inject_failure {
                    Err("injected failure".to_string())
                } else {
                    let t0 = std::time::Instant::now();
                    let rr = mf(&mut self.wasm, &hs).and_then(|h| self.check(h));
                    prof_op("manifold", hs.len(), 0, 0, t0);
                    rr
                };
                match r {
                    Ok(h) => {
                        self.manifold_ops += 1;
                        return Ok(Slot::Solid(h));
                    }
                    Err(e) => self.degrade(e)?,
                }
            }
        }

        let mut meshes = Vec::with_capacity(ids.len());
        for (&id, slot) in ids.iter().zip(&slots) {
            meshes.push(
                self.mesh_for(arena.get(id).hash, slot)
                    .map_err(Fail::Backend)?,
            );
        }
        let prof_tris: usize = meshes.iter().map(|m| m.triangles.len()).sum();
        let prof_col = meshes.iter().filter(|m| m.has_regions()).count();
        let t_bsp = std::time::Instant::now();
        let bsp_out = fallback(&meshes);
        prof_op("bsp", meshes.len(), prof_tris, prof_col, t_bsp);
        self.fallback_ops += 1;
        let t_re = std::time::Instant::now();
        let re_slot = self.reimport(bsp_out);
        prof_op("reimport", 1, prof_tris, 0, t_re);
        Ok(re_slot)
    }

    /// Booleana su Manifold con operandi mesh colorati: geometria in Manifold, colori per
    /// triangolo sorgente piu' vicino (deterministico: a parita' di distanza vince l'indice minore).
    fn combine_colored<M>(
        &mut self,
        arena: &IrArena,
        ids: &[NodeId],
        slots: &[Slot],
        manifold: M,
    ) -> Result<Slot, String>
    where
        M: FnOnce(&mut Wasm, &[Handle]) -> Result<Handle, String>,
    {
        if self.inject_failure {
            return Err("injected failure".to_string());
        }
        // 1) un handle per operando: i solidi usano il proprio, le mesh vengono importate
        let mut hs: Vec<Handle> = Vec::with_capacity(slots.len());
        let mut temp: Vec<Handle> = Vec::new();
        let mut import_err: Option<String> = None;
        for s in slots {
            match s {
                Slot::Solid(h) => hs.push(*h),
                Slot::Mesh(m) => {
                    self.conversions += 1;
                    match self.wasm.import_mesh(m) {
                        Ok(h) => {
                            temp.push(h);
                            hs.push(h);
                        }
                        Err(e) => {
                            import_err = Some(e);
                            break;
                        }
                    }
                }
            }
        }
        let result = match import_err {
            Some(e) => Err(e),
            None => manifold(&mut self.wasm, &hs).and_then(|h| self.check(h)),
        };
        for h in temp {
            self.wasm.delete(h);
        }
        let rh = result?;
        let exported = self.wasm.export_mesh(rh, &HashMap::new());
        self.wasm.delete(rh);
        let mut out = exported?;
        if out.triangles.is_empty() {
            return Ok(self.reimport(out));
        }

        // 2) sorgenti: mesh di ogni operando con le sue regioni
        let mut verts: Vec<[f64; 3]> = Vec::new();
        let mut tris: Vec<[u32; 3]> = Vec::new();
        let mut regs: Vec<u32> = Vec::new();
        for (&id, s) in ids.iter().zip(slots) {
            let m = self.mesh_for(arena.get(id).hash, s)?;
            let base = verts.len() as u32;
            verts.extend(m.vertices.iter().map(|v| [v.x, v.y, v.z]));
            for (i, t) in m.triangles.iter().enumerate() {
                tris.push([t[0] + base, t[1] + base, t[2] + base]);
                regs.push(m.region_of(i));
            }
        }
        let bvh = forma_spatial::Bvh::new(&verts, &tris).map_err(|e| format!("bvh colore: {e}"))?;

        // 3) colore per triangolo del risultato
        let mut regions: Vec<u32> = Vec::with_capacity(out.triangles.len());
        for t in &out.triangles {
            let (a, b, c) = (
                out.vertices[t[0] as usize],
                out.vertices[t[1] as usize],
                out.vertices[t[2] as usize],
            );
            let p = [
                (a.x + b.x + c.x) / 3.0,
                (a.y + b.y + c.y) / 3.0,
                (a.z + b.z + c.z) / 3.0,
            ];
            regions.push(regs[bvh.nearest(p).tri as usize]);
        }
        out.regions = if regions.iter().all(|&r| r == 0) {
            Vec::new()
        } else {
            regions
        };
        Ok(self.reimport(out))
    }
    /// Rende tracciabile un solido: una foglia appena importata ha gia' un `originalID`
    /// unico; ogni altro nodo (puo' condividere l'id con un figlio) passa da `as_original`.
    fn track_solid(&mut self, h: Handle, fresh: bool) -> Result<Option<(Handle, u32)>, String> {
        if fresh {
            let id = self.wasm.original_id(h)?;
            if id >= 0 {
                return Ok(Some((h, id as u32)));
            }
        }
        let n = self.wasm.as_original(h)?;
        let n = self.check(n)?;
        let id = self.wasm.original_id(n)?;
        if id >= 0 {
            Ok(Some((n, id as u32)))
        } else {
            self.wasm.delete(n);
            Ok(None)
        }
    }

    /// Applica la regione al risultato di un nodo.
    fn paint_slot(&mut self, slot: Slot, region: u32, fresh: bool) -> Result<Slot, Fail> {
        match slot {
            Slot::Mesh(m) => {
                let mut m = (*m).clone();
                m.set_all_regions(region);
                Ok(Slot::Mesh(Arc::new(m)))
            }
            Slot::Solid(h) => {
                match self.track_solid(h, fresh) {
                    Ok(Some((nh, id))) => {
                        self.region_of_id.insert(id, region);
                        return Ok(Slot::Solid(nh));
                    }
                    Ok(None) => {}
                    Err(e) => self.degrade(e)?,
                }
                // Non tracciabile: colora la mesh e resta nel mondo BSP.
                let mut m = self
                    .wasm
                    .export_mesh(h, &self.region_of_id)
                    .map_err(Fail::Backend)?;
                m.set_all_regions(region);
                Ok(Slot::Mesh(Arc::new(m)))
            }
        }
    }

    fn eval(&mut self, arena: &IrArena, id: NodeId) -> Result<Slot, Fail> {
        let node = arena.get(id);
        if let Some(s) = self.slots.get(&node.hash) {
            return Ok(s.clone());
        }
        let slot = match &node.op {
            op @ (IrOp::Box { .. }
            | IrOp::Cylinder { .. }
            | IrOp::Sphere { .. }
            | IrOp::Torus { .. }) => {
                validate_primitive(op)?;
                let mut mesh = match op {
                    IrOp::Box { x, y, z, center } => tessellate_box(*x, *y, *z, *center),
                    IrOp::Cylinder {
                        r_bottom,
                        r_top,
                        h,
                        segments,
                        center,
                    } => tessellate_cylinder(*r_bottom, *r_top, *h, *segments, *center),
                    IrOp::Sphere { r, segments } => tessellate_sphere(*r, *segments),
                    IrOp::Torus {
                        major_r,
                        minor_r,
                        major_segments,
                        minor_segments,
                    } => tessellate_torus(*major_r, *minor_r, *major_segments, *minor_segments),
                    _ => unreachable!(),
                };
                mesh.weld_vertices(1e-9);
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Polyhedron {
                vertices,
                triangles,
            } => {
                validate_primitive(&node.op)?;
                let mut mesh = forma_kernel::build_polyhedron_mesh(vertices, triangles)?;
                mesh.weld_vertices(1e-9);
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Extrude {
                profile,
                height,
                twist_rad,
                scale_top,
            } => {
                let region = forma_kernel::region::realize_region(arena, *profile)?;
                let mesh =
                    forma_kernel::sweep::extrude_region(&region, *height, *twist_rad, *scale_top)?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Revolve {
                profile,
                angle_rad,
                segments,
            } => {
                let region = forma_kernel::region::realize_region(arena, *profile)?;
                let mesh = forma_kernel::sweep::revolve_region(&region, *angle_rad, *segments)?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Transform { child, matrix } => {
                let child_hash = arena.get(*child).hash;
                let slot = self.eval(arena, *child)?;
                let attempt = if let Slot::Solid(h) = &slot {
                    let r = if self.inject_failure {
                        Err("injected failure".to_string())
                    } else {
                        self.wasm.transform(*h, &matrix.0)
                    };
                    Some(r.and_then(|n| self.check(n)))
                } else {
                    None
                };
                match attempt {
                    Some(Ok(n)) => {
                        self.manifold_ops += 1;
                        Slot::Solid(n)
                    }
                    other => {
                        if let Some(Err(e)) = other {
                            self.degrade(e)?;
                        }
                        let m = self.mesh_for(child_hash, &slot).map_err(Fail::Backend)?;
                        let mut m = (*m).clone();
                        m.transform(matrix);
                        self.fallback_ops += 1;
                        self.reimport(m)
                    }
                }
            }
            IrOp::Union(children) => {
                if children.len() == 1 {
                    self.eval(arena, children[0])?
                } else {
                    self.combine(
                        arena,
                        children,
                        |w, hs| w.boolean(hs, Op::Add),
                        csg_union_many,
                    )?
                }
            }
            IrOp::Sweep {
                profile,
                path,
                twist_rad,
                scale_end,
            } => {
                let mesh = forma_kernel::sweep::sweep_from_ir(
                    arena, *profile, *path, *twist_rad, *scale_end,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::SweepGuide {
                profile,
                path,
                guide,
                twist_rad,
                scale_end,
            } => {
                let mesh = forma_kernel::sweep::sweep_from_ir_guided(
                    arena, *profile, *path, *guide, *twist_rad, *scale_end,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Loft {
                sections,
                zs,
                samples,
                smooth,
                steps,
            } => {
                let mesh = forma_kernel::loft::loft_from_ir(
                    arena, sections, zs, *samples, *smooth, *steps,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::LoftGuide {
                sections,
                zs,
                guide,
                samples,
                smooth,
                steps,
            } => {
                let mesh = forma_kernel::loft::loft_from_ir_guided(
                    arena, sections, zs, *guide, *samples, *smooth, *steps,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Patch {
                kind,
                curves,
                grid,
                rows,
                cols,
                thickness,
                u_steps,
                v_steps,
            } => {
                let mesh = forma_kernel::patch::patch_from_ir(
                    arena,
                    *kind,
                    curves,
                    grid,
                    *rows,
                    *cols,
                    *thickness,
                    *u_steps,
                    *v_steps,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Thread {
                d,
                pitch,
                length,
                depth,
                internal,
                lead_in,
                segments,
            } => {
                let mesh = forma_kernel::thread::thread_mesh(
                    *d,
                    *pitch,
                    *length,
                    *depth,
                    *internal,
                    *lead_in,
                    *segments,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Heightmap {
                w,
                h,
                pixels,
                width,
                height,
                depth,
                base,
            } => {
                let mesh = forma_kernel::patch::heightmap_mesh(
                    *w, *h, pixels, *width, *height, *depth, *base,
                )?;
                self.conversions += 1;
                match self.wasm.import_mesh(&mesh) {
                    Ok(h) => Slot::Solid(h),
                    Err(e) => {
                        self.degrade(e)?;
                        self.fallback_ops += 1;
                        Slot::Mesh(Arc::new(mesh))
                    }
                }
            }
            IrOp::Hull(children) => self.combine(arena, children, |w, hs| w.hull(hs), csg_hull)?,
            IrOp::Intersection(children) => match children.len() {
                0 => self.reimport(Mesh::default()),
                1 => self.eval(arena, children[0])?,
                _ => self.combine(
                    arena,
                    children,
                    |w, hs| w.boolean(hs, Op::Intersect),
                    |ms| {
                        let mut acc = (*ms[0]).clone();
                        for m in &ms[1..] {
                            acc = csg_intersection(&acc, m);
                        }
                        acc
                    },
                )?,
            },
            IrOp::Difference { base, subtract } => {
                let base_box = self.bounds.bounds(arena, *base)?;
                let mut ids = vec![*base];
                for &sid in subtract {
                    let sb = self.bounds.bounds(arena, sid)?;
                    let touches = matches!(
                        (base_box, sb),
                        (Some(b), Some(s)) if b.intersects(&expand(&s, 1e-3))
                    );
                    if touches {
                        ids.push(sid);
                    }
                }
                if ids.len() == 1 {
                    self.eval(arena, *base)?
                } else {
                    self.combine(
                        arena,
                        &ids,
                        |w, hs| w.boolean(hs, Op::Subtract),
                        |ms| csg_difference_many((*ms[0]).clone(), &ms[1..]),
                    )?
                }
            }
            IrOp::Paint { child, rgba } => {
                // Sempre `as_original`: due colori sullo stesso figlio non devono condividere l'id.
                let s = self.eval(arena, *child)?;
                self.paint_slot(s, *rgba, false)?
            }
            IrOp::PaintDecal {
                child,
                shape,
                frame,
                rgba,
                depth,
            } => {
                let reg = forma_kernel::region::realize_region(arena, *shape)?;
                let (frame, rgba, depth) = (*frame, *rgba, *depth);
                self.paint_unary(arena, *child, |m| {
                    forma_kernel::paint::paint_decal_mesh(m, &reg, frame, depth, rgba);
                    Ok(())
                })?
            }
            IrOp::PaintWhere {
                child,
                region,
                rgba,
            } => {
                let sdf = forma_kernel::field::Sdf::from_ir(arena, *region, &mut |n| {
                    let s = self.eval(arena, n).map_err(|e| match e {
                        Fail::Kernel(k) => k,
                        Fail::Backend(b) => KernelError::Backend(b),
                    })?;
                    self.mesh_for(arena.get(n).hash, &s)
                        .map_err(KernelError::Backend)
                })?;
                let mask_bounds = forma_kernel::field::field_extent(arena, *region).ok();
                let rgba = *rgba;
                self.paint_unary(arena, *child, |m| {
                    forma_kernel::paint::paint_where_mesh(m, &sdf, mask_bounds, rgba);
                    Ok(())
                })?
            }
            IrOp::PaintGradient {
                child,
                p0,
                p1,
                axis,
                use_axis,
                from,
                to,
            } => {
                let (p0, p1, axis, use_axis, from, to) = (*p0, *p1, *axis, *use_axis, *from, *to);
                self.paint_unary(arena, *child, |m| {
                    forma_kernel::paint::paint_gradient_mesh(m, p0, p1, axis, use_axis, from, to);
                    Ok(())
                })?
            }
            IrOp::PaintByNormal {
                child,
                dir,
                cos_angle,
                rgba,
            } => {
                let (dir, cos_angle, rgba) = (*dir, *cos_angle, *rgba);
                self.paint_unary(arena, *child, |m| {
                    forma_kernel::paint::paint_by_normal_mesh(m, dir, cos_angle, rgba);
                    Ok(())
                })?
            }
            IrOp::PaintCurvature {
                child,
                threshold,
                convex,
                rgba,
            } => {
                let (threshold, convex, rgba) = (*threshold, *convex, *rgba);
                self.paint_unary(arena, *child, |m| {
                    forma_kernel::paint::paint_curvature_mesh(m, threshold, convex, rgba);
                    Ok(())
                })?
            }
            IrOp::PaintTexture {
                child,
                kind,
                scale,
                seed,
                from,
                to,
            } => {
                let (kind, scale, seed, from, to) = (*kind, *scale, *seed, *from, *to);
                self.paint_unary(arena, *child, |m| {
                    forma_kernel::paint::paint_texture_mesh(m, kind, scale, seed, from, to);
                    Ok(())
                })?
            }
            IrOp::Refine { child, max_edge } => {
                if !self.allow_fallback {
                    return Err(Fail::Kernel(unsupported_error(&node.op)));
                }
                let max_edge = *max_edge;
                self.bsp_unary(arena, *child, |m| {
                    m.refine(max_edge, 2_000_000).map(|_| ()).map_err(|_| {
                        KernelError::InvalidDimensions(
                            "refine: `max_edge` is too small (triangle cap or no convergence)",
                        )
                    })
                })?
            }
            IrOp::Smooth {
                child,
                iterations,
                lambda,
                taubin,
            } => {
                if !self.allow_fallback {
                    return Err(Fail::Kernel(unsupported_error(&node.op)));
                }
                let (iterations, lambda, taubin) = (*iterations, *lambda, *taubin != 0);
                self.bsp_unary(arena, *child, |m| {
                    m.smooth(iterations, lambda, taubin)
                        .map(|_| ())
                        .map_err(|_| {
                            KernelError::InvalidDimensions("smooth: `lambda` must be in (0, 1]")
                        })
                })?
            }
            IrOp::Simplify { child, tolerance } => {
                if !self.allow_fallback {
                    return Err(Fail::Kernel(unsupported_error(&node.op)));
                }
                let tolerance = *tolerance;
                self.bsp_unary(arena, *child, |m| {
                    m.simplify(tolerance).map(|_| ()).map_err(|_| {
                        KernelError::InvalidDimensions(
                            "simplify: `tolerance` is too large, the clustered mesh is no longer a valid solid",
                        )
                    })
                })?
            }
            IrOp::FToSolid { .. } => {
                let (mesh, dropped) = forma_kernel::field::realize_field_solid_counted(
                    arena,
                    id,
                    forma_kernel::field::HARD_MAX_CELLS,
                )
                .map_err(Fail::Kernel)?;
                self.dropped_components += dropped as u64;
                self.reimport(mesh)
            }
            other => {
                return Err(Fail::Kernel(unsupported_error(other)));
            }
        };
        let slot = match self.paint.get(&node.hash).copied() {
            None => slot,
            Some(region) => {
                let fresh = matches!(
                    node.op,
                    IrOp::Box { .. }
                        | IrOp::Cylinder { .. }
                        | IrOp::Sphere { .. }
                        | IrOp::Torus { .. }
                        | IrOp::Polyhedron { .. }
                        | IrOp::Extrude { .. }
                        | IrOp::Revolve { .. }
                        | IrOp::Sweep { .. }
                        | IrOp::SweepGuide { .. }
                        | IrOp::Loft { .. }
                        | IrOp::LoftGuide { .. }
                        | IrOp::Patch { .. }
                        | IrOp::Thread { .. }
                        | IrOp::Heightmap { .. }
                );
                self.paint_slot(slot, region, fresh)?
            }
        };
        self.slots.insert(node.hash, slot.clone());
        Ok(slot)
    }
}

impl Drop for ManifoldKernel {
    fn drop(&mut self) {
        let mut hs: Vec<Handle> = self
            .slots
            .values()
            .filter_map(|s| match s {
                Slot::Solid(h) => Some(*h),
                Slot::Mesh(_) => None,
            })
            .collect();
        hs.sort_unstable();
        hs.dedup();
        for h in hs {
            self.wasm.delete(h);
        }
    }
}

impl GeometryKernel for ManifoldKernel {
    fn set_region(&mut self, hash: IrHash, region: u32) {
        if region == 0 {
            self.paint.remove(&hash);
        } else {
            self.paint.insert(hash, region);
        }
    }

    fn backend_name(&self) -> &'static str {
        if self.allow_fallback {
            "manifold-wasm+bsp-fallback"
        } else {
            "manifold-wasm"
        }
    }

    fn evaluate(&mut self, arena: &IrArena, root: NodeId) -> Result<Arc<Mesh>, KernelError> {
        let hash = arena.get(root).hash;
        if let Some(m) = self.meshes.get(&hash) {
            self.cache_hits += 1;
            return Ok(Arc::clone(m));
        }
        self.cache_misses += 1;
        let r = self.eval(arena, root);
        let slot = r.map_err(|f| self.kerr(f))?;
        let r = self.mesh_for(hash, &slot);
        if let Ok(m) = &r { forma_kernel::field::region_hist("risultato finale", m); }
        r.map_err(|e| self.kerr(Fail::Backend(e)))
    }

    fn stats(&self) -> KernelStats {
        KernelStats {
            cache_hits: self.cache_hits,
            cache_misses: self.cache_misses,
            manifold_ops: self.manifold_ops,
            fallback_ops: self.fallback_ops,
            conversions: self.conversions,
            dropped_components: self.dropped_components,
            ..KernelStats::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forma_ir::Mat4;
    use forma_kernel::FallbackMeshKernel;
    use forma_kernel::shape2::Region;

    fn drilled_plate(arena: &mut IrArena, nx: usize, ny: usize, far: usize) -> NodeId {
        let plate = arena.box3(10.0 * nx as f64 + 10.0, 10.0 * ny as f64 + 10.0, 5.0, true);
        let hole = arena.cylinder(2.0, 2.0, 8.0, 16, true);
        let mut cutters = Vec::new();
        for i in 0..nx {
            for j in 0..ny {
                let x = (i as f64 - (nx as f64 - 1.0) / 2.0) * 10.0;
                let y = (j as f64 - (ny as f64 - 1.0) / 2.0) * 10.0;
                cutters.push(arena.transform(hole, Mat4::translation(x, y, 0.0)));
            }
        }
        for k in 0..far {
            cutters
                .push(arena.transform(hole, Mat4::translation(500.0 + 20.0 * k as f64, 0.0, 0.0)));
        }
        arena.difference(plate, cutters)
    }

    fn with_bosses(arena: &mut IrArena, drilled: NodeId) -> NodeId {
        let boss = arena.cylinder(2.0, 2.0, 4.0, 16, false);
        let mut parts = vec![drilled];
        for i in 0..3 {
            parts.push(arena.transform(boss, Mat4::translation(i as f64 * 10.0 - 5.0, 5.0, 2.5)));
        }
        arena.union(parts)
    }

    #[test]
    fn drilled_plate_matches_fallback_volume_and_is_closed() {
        let mut arena = IrArena::new();
        let root = drilled_plate(&mut arena, 4, 3, 4);
        let mut k = ManifoldKernel::new().expect("wasm");
        let m = k.evaluate(&arena, root).expect("manifold");
        let mut f = FallbackMeshKernel::new();
        let fm = f.evaluate(&arena, root).expect("fallback");
        assert!(m.check_manifold().is_closed_manifold);
        assert!(
            (m.volume_mm3() - fm.volume_mm3()).abs() < 1e-3,
            "{} vs {}",
            m.volume_mm3(),
            fm.volume_mm3()
        );
        assert_eq!(m.aabb(), fm.aabb());
        assert_eq!(
            k.stats().fallback_ops,
            0,
            "nessun fallback sul percorso normale"
        );
        assert!(k.stats().manifold_ops > 0);
    }

    #[test]
    fn multi_boss_union_is_closed_manifold_with_exact_volume() {
        let mut arena = IrArena::new();
        let d = drilled_plate(&mut arena, 4, 3, 0);
        let root = with_bosses(&mut arena, d);
        let mut k = ManifoldKernel::new().expect("wasm");
        let m = k.evaluate(&arena, root).expect("manifold");
        assert!(m.check_manifold().is_closed_manifold);
        assert!(
            (m.volume_mm3() - 9412.198).abs() < 1e-2,
            "{}",
            m.volume_mm3()
        );
    }

    #[test]
    fn evaluation_is_deterministic_and_cached() {
        let mut arena = IrArena::new();
        let d = drilled_plate(&mut arena, 3, 2, 1);
        let root = with_bosses(&mut arena, d);
        let mut a = ManifoldKernel::new().expect("wasm");
        let mut b = ManifoldKernel::new().expect("wasm");
        let (ma, mb) = (
            a.evaluate(&arena, root).unwrap(),
            b.evaluate(&arena, root).unwrap(),
        );
        assert_eq!(*ma, *mb);
        assert!(Arc::ptr_eq(&ma, &a.evaluate(&arena, root).unwrap()));
        assert_eq!(a.cache_hits, 1);
    }

    #[test]
    fn errors_match_fallback_kernel() {
        let mut arena = IrArena::new();
        let bad = arena.box3(0.0, 1.0, 1.0, false);
        let mut k = ManifoldKernel::new().expect("wasm");
        let mut f = FallbackMeshKernel::new();
        assert_eq!(
            k.evaluate(&arena, bad).unwrap_err(),
            f.evaluate(&arena, bad).unwrap_err()
        );
    }

    #[test]
    fn injected_manifold_failure_falls_back_per_operation() {
        let mut arena = IrArena::new();
        let d = drilled_plate(&mut arena, 3, 2, 0);
        let root = with_bosses(&mut arena, d);
        let mut k = ManifoldKernel::new().expect("wasm");
        k.inject_failure = true;
        let m = k
            .evaluate(&arena, root)
            .expect("il fallback deve coprire l'errore");
        let mut f = FallbackMeshKernel::new();
        let fm = f.evaluate(&arena, root).expect("fallback puro");
        assert!(k.stats().fallback_ops > 0);
        assert!(k.last_error.is_some());
        assert!(
            (m.volume_mm3() - fm.volume_mm3()).abs() < 1e-3,
            "{} vs {}",
            m.volume_mm3(),
            fm.volume_mm3()
        );
    }

    #[test]
    fn strict_mode_reports_the_backend_error() {
        let mut arena = IrArena::new();
        let root = drilled_plate(&mut arena, 2, 2, 0);
        let mut k = ManifoldKernel::new().expect("wasm").with_fallback(false);
        k.inject_failure = true;
        assert!(matches!(
            k.evaluate(&arena, root),
            Err(KernelError::Backend(_))
        ));
    }

    #[test]
    fn cone_imports_without_fallback() {
        let mut arena = IrArena::new();
        let cone = arena.cylinder(2.0, 0.0, 5.0, 16, false);
        let mut k = ManifoldKernel::new().expect("wasm");
        let m = k.evaluate(&arena, cone).expect("cone");
        assert_eq!(k.stats().fallback_ops, 0);
        assert!(m.volume_mm3() > 0.0);
    }

    #[test]
    fn extrude_and_revolve_with_hole_match_fallback_without_fallback_ops() {
        let mut arena = IrArena::new();
        let outer = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let hole = vec![[3.0, 3.0], [7.0, 3.0], [7.0, 7.0], [3.0, 7.0]];
        let reg = Region::polygon(&outer, &[hole]).unwrap();
        let prof = arena.shape2(reg);
        let ext = arena.intern(IrOp::Extrude {
            profile: prof,
            height: 6.0,
            twist_rad: 0.0,
            scale_top: [1.0, 1.0],
        });

        let rev_reg =
            Region::polygon(&[[2.0, 0.0], [8.0, 0.0], [8.0, 6.0], [2.0, 6.0]], &[]).unwrap();
        let rev_prof = arena.shape2(rev_reg);
        let rev = arena.intern(IrOp::Revolve {
            profile: rev_prof,
            angle_rad: std::f64::consts::TAU,
            segments: 64,
        });

        let mut k = ManifoldKernel::new().expect("wasm");
        let mut f = FallbackMeshKernel::new();

        for node in [ext, rev] {
            let km = k.evaluate(&arena, node).expect("manifold sweep");
            let fm = f.evaluate(&arena, node).expect("fallback sweep");
            assert!(km.check_manifold().is_closed_manifold);
            assert!((km.volume_mm3() - fm.volume_mm3()).abs() < 1e-3);
            assert_eq!(km.aabb(), fm.aabb());
        }
        assert_eq!(k.stats().fallback_ops, 0);
    }

    fn painted_pair(arena: &mut IrArena) -> (NodeId, NodeId, NodeId) {
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let b0 = arena.box3(8.0, 8.0, 8.0, true);
        let b = arena.transform(b0, Mat4::translation(5.0, 0.0, 0.0));
        (a, b0, b)
    }

    #[test]
    fn m39_regions_survive_boolean_ops_and_match_fallback() {
        let mut arena = IrArena::new();
        let (a, b0, b) = painted_pair(&mut arena);
        let roots = [
            arena.union(vec![a, b]),
            arena.difference(a, vec![b]),
            arena.intersection(vec![a, b]),
        ];
        for root in roots {
            let mut k = ManifoldKernel::new().expect("wasm");
            k.set_region(arena.hash_of(a), 1);
            k.set_region(arena.hash_of(b0), 2);
            let m = k.evaluate(&arena, root).expect("manifold");
            let mut f = FallbackMeshKernel::new();
            f.set_region(arena.hash_of(a), 1);
            f.set_region(arena.hash_of(b0), 2);
            let fm = f.evaluate(&arena, root).expect("fallback");
            assert_eq!(k.stats().fallback_ops, 0, "deve restare su Manifold");
            for r in [1u32, 2] {
                let (am, af) = (m.area_of_region(r), fm.area_of_region(r));
                assert!(am > 1.0, "regione {r} assente in Manifold: {am}");
                assert!(
                    (am - af).abs() < 1e-3,
                    "regione {r}: manifold {am} vs fallback {af}"
                );
            }
            assert!((m.area_of_region(1) + m.area_of_region(2) - m.area_mm2()).abs() < 1e-6);
        }
    }

    #[test]
    fn m39_painting_an_aliasing_node_does_not_recolor_its_child() {
        let mut arena = IrArena::new();
        let (a, b0, b) = painted_pair(&mut arena);
        let u = arena.union(vec![a, b]);
        let mut k = ManifoldKernel::new().expect("wasm");
        k.set_region(arena.hash_of(a), 1);
        k.set_region(arena.hash_of(b0), 2);
        k.set_region(arena.hash_of(b), 3);
        let m = k.evaluate(&arena, u).expect("manifold");
        let mut f = FallbackMeshKernel::new();
        f.set_region(arena.hash_of(a), 1);
        f.set_region(arena.hash_of(b0), 2);
        f.set_region(arena.hash_of(b), 3);
        let fm = f.evaluate(&arena, u).expect("fallback");
        for r in [1u32, 2, 3] {
            assert!(
                (m.area_of_region(r) - fm.area_of_region(r)).abs() < 1e-3,
                "regione {r}: {} vs {}",
                m.area_of_region(r),
                fm.area_of_region(r)
            );
        }
        assert!(m.area_of_region(3) > 1.0);
        assert_eq!(m.area_of_region(2), 0.0);
    }

    #[test]
    fn m39_regions_survive_per_operation_fallback() {
        let mut arena = IrArena::new();
        let (a, b0, b) = painted_pair(&mut arena);
        let u = arena.union(vec![a, b]);
        let mut k = ManifoldKernel::new().expect("wasm");
        k.inject_failure = true;
        k.set_region(arena.hash_of(a), 1);
        k.set_region(arena.hash_of(b0), 2);
        let m = k
            .evaluate(&arena, u)
            .expect("il fallback deve coprire l'errore");
        assert!(k.stats().fallback_ops > 0);
        assert!(m.area_of_region(1) > 1.0 && m.area_of_region(2) > 1.0);
    }
    #[test]
    fn m40_paint_nodes_match_fallback_on_boolean_ops() {
        let (red, blue) = (0xFF00_00FFu32, 0x0000_FFFFu32);
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let b0 = arena.box3(8.0, 8.0, 8.0, true);
        let b = arena.transform(b0, Mat4::translation(5.0, 0.0, 0.0));
        let pa = arena.paint(a, red).unwrap();
        let pb = arena.paint(b, blue).unwrap();
        let roots = [
            arena.union(vec![pa, pb]),
            arena.difference(pa, vec![pb]),
            arena.intersection(vec![pa, pb]),
        ];
        for root in roots {
            let mut k = ManifoldKernel::new().expect("wasm");
            let m = k.evaluate(&arena, root).expect("manifold");
            let mut f = FallbackMeshKernel::new();
            let fm = f.evaluate(&arena, root).expect("fallback");
            assert_eq!(k.stats().fallback_ops, 0, "deve restare su Manifold");
            for c in [red, blue] {
                let (am, af) = (m.area_of_region(c), fm.area_of_region(c));
                assert!(am > 1.0, "colore {c:08x} assente in Manifold: {am}");
                assert!(
                    (am - af).abs() < 1e-3,
                    "{c:08x}: manifold {am} vs fallback {af}"
                );
            }
        }
    }

    #[test]
    fn m40_two_colors_on_a_shared_child_do_not_mix_in_manifold() {
        let (red, blue) = (0xFF00_00FFu32, 0x0000_FFFFu32);
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        // shift anche in Y e Z: niente facce complanari (la regione di un overlap complanare e' ambigua)
        let t = arena.transform(a, Mat4::translation(6.0, 2.0, 2.0));
        let pa = arena.paint(a, red).unwrap();
        let pb = arena.paint(t, blue).unwrap();
        let u = arena.union(vec![pa, pb]);
        let mut k = ManifoldKernel::new().expect("wasm");
        let m = k.evaluate(&arena, u).expect("manifold");
        let mut f = FallbackMeshKernel::new();
        let fm = f.evaluate(&arena, u).expect("fallback");
        for c in [red, blue] {
            assert!(m.area_of_region(c) > 100.0, "{c:08x}");
            assert!((m.area_of_region(c) - fm.area_of_region(c)).abs() < 1e-3);
        }
        assert!((m.area_of_region(red) + m.area_of_region(blue) - m.area_mm2()).abs() < 1e-6);
    }

    #[test]
    fn m40_paint_survives_per_operation_fallback() {
        let (red, blue) = (0xFF00_00FFu32, 0x0000_FFFFu32);
        let mut arena = IrArena::new();
        let a = arena.box3(10.0, 10.0, 10.0, true);
        let b0 = arena.box3(8.0, 8.0, 8.0, true);
        let b = arena.transform(b0, Mat4::translation(5.0, 0.0, 0.0));
        let pa = arena.paint(a, red).unwrap();
        let pb = arena.paint(b, blue).unwrap();
        let u = arena.union(vec![pa, pb]);
        let mut k = ManifoldKernel::new().expect("wasm");
        k.inject_failure = true;
        let m = k
            .evaluate(&arena, u)
            .expect("il fallback deve coprire l'errore");
        assert!(k.stats().fallback_ops > 0);
        assert!(m.area_of_region(red) > 1.0 && m.area_of_region(blue) > 1.0);
    }
    #[test]
    fn polyhedron_tetrahedron_imports_without_fallback() {
        let mut arena = IrArena::new();
        let poly = arena.intern(IrOp::Polyhedron {
            vertices: vec![
                [0.0, 0.0, 0.0],
                [10.0, 0.0, 0.0],
                [0.0, 10.0, 0.0],
                [0.0, 0.0, 10.0],
            ],
            triangles: vec![[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]],
        });
        let mut k = ManifoldKernel::new().expect("wasm");
        let mut f = FallbackMeshKernel::new();
        let km = k.evaluate(&arena, poly).expect("manifold polyhedron");
        let fm = f.evaluate(&arena, poly).expect("fallback polyhedron");
        assert!(km.check_manifold().is_closed_manifold);
        assert!((km.volume_mm3() - fm.volume_mm3()).abs() < 1e-3);
        assert_eq!(k.stats().fallback_ops, 0);
    }
}

/// Con `FORMA_PROFILE` stampa le operazioni che durano piu' di 0,2 s (diagnostica, nessun effetto).
fn prof_op(kind: &str, n: usize, tris: usize, colored: usize, t0: std::time::Instant) {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("FORMA_PROFILE").is_some()) {
        return;
    }
    let s = t0.elapsed().as_secs_f64();
    if s >= 0.2 {
        eprintln!("[bool] {kind:<9} operandi={n} tri_in={tris} colorate={colored} {s:.2}s");
    }
}

/// `FORMA_COLOR_LOOKUP=0` disattiva le booleane Manifold con mesh colorate (torna al BSP).
fn color_lookup_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("FORMA_COLOR_LOOKUP")
            .map(|v| v != "0")
            .unwrap_or(true)
    })
}