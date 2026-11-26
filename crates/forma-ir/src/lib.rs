//! IR geometrica e hash-consing BLAKE3 per Forma (M-06).

pub mod hash;
pub mod node;

pub use hash::{IrHash, IrHasher, canonical_f64_bits};
pub use node::{IrNode, IrOp, Mat4, NodeId};

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ArenaStats {
    pub total_requests: u64,
    pub dedup_hits: u64,
    pub unique_nodes: usize,
}

/// Arena hash-consed per il DAG geometrico CSG.
/// Garantisce che ogni sotto-albero geometricamente identico condivida un unico `NodeId` e `IrHash`.
#[derive(Debug, Clone, Default)]
pub struct IrArena {
    nodes: Vec<IrNode>,
    by_hash: HashMap<IrHash, NodeId>,
    total_requests: u64,
    dedup_hits: u64,
}

impl IrArena {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, id: NodeId) -> &IrNode {
        &self.nodes[id.0 as usize]
    }

    pub fn hash_of(&self, id: NodeId) -> IrHash {
        self.nodes[id.0 as usize].hash
    }

    pub fn nodes(&self) -> &[IrNode] {
        &self.nodes
    }

    pub fn stats(&self) -> ArenaStats {
        ArenaStats {
            total_requests: self.total_requests,
            dedup_hits: self.dedup_hits,
            unique_nodes: self.nodes.len(),
        }
    }

    /// Inserisce un'operazione nell'arena applicando canonicalizzazione, appiattimento associativo
    /// e deduplicazione BLAKE3.
    pub fn intern(&mut self, op: IrOp) -> NodeId {
        self.total_requests += 1;

        let op = match op {
            IrOp::Union(children) => {
                // Appiattimento associativo: Union([Union(A, B), C]) -> Union([A, B, C])
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Union(flat)
            }
            IrOp::Intersection(children) => {
                // Appiattimento associativo: Intersection([Intersection(A, B), C]) -> Intersection([A, B, C])
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Intersection(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Intersection(flat)
            }
            IrOp::Hull(mut children) => {
                children.sort_by_key(|&id| self.hash_of(id));
                children.dedup();
                if children.len() == 1 {
                    self.dedup_hits += 1;
                    return children[0];
                }
                IrOp::Hull(children)
            }
            IrOp::Difference { base, subtract } => {
                // Appiattimento associativo: (base - S1) - S2 -> base - (S1 U S2)
                let (real_base, mut flat_sub) = match &self.nodes[base.0 as usize].op {
                    IrOp::Difference {
                        base: inner_base,
                        subtract: inner_sub,
                    } => {
                        let mut v = Vec::with_capacity(inner_sub.len() + subtract.len());
                        v.extend_from_slice(inner_sub);
                        (*inner_base, v)
                    }
                    _ => (base, Vec::with_capacity(subtract.len())),
                };
                for id in subtract {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union(inner) => flat_sub.extend_from_slice(inner),
                        _ => flat_sub.push(id),
                    }
                }
                flat_sub.sort_by_key(|&id| self.hash_of(id));
                flat_sub.dedup();
                if flat_sub.is_empty() {
                    self.dedup_hits += 1;
                    return real_base;
                }
                IrOp::Difference {
                    base: real_base,
                    subtract: flat_sub,
                }
            }
            IrOp::Transform { child, matrix } => {
                if matrix == Mat4::IDENTITY {
                    self.dedup_hits += 1;
                    return child;
                }
                // Composizione affine: Transform(Transform(c, M1), M2) -> Transform(c, M2 * M1)
                if let IrOp::Transform {
                    child: inner_child,
                    matrix: inner_mat,
                } = self.nodes[child.0 as usize].op
                {
                    let combined = matrix.mul(&inner_mat);
                    if combined == Mat4::IDENTITY {
                        self.dedup_hits += 1;
                        return inner_child;
                    }
                    IrOp::Transform {
                        child: inner_child,
                        matrix: combined,
                    }
                } else {
                    IrOp::Transform { child, matrix }
                }
            }
            IrOp::Union2(children) => {
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union2(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Union2(flat)
            }
            IrOp::Intersection2(children) => {
                let mut flat = Vec::with_capacity(children.len());
                for id in children {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Intersection2(inner) => flat.extend_from_slice(inner),
                        _ => flat.push(id),
                    }
                }
                flat.sort_by_key(|&id| self.hash_of(id));
                flat.dedup();
                if flat.len() == 1 {
                    self.dedup_hits += 1;
                    return flat[0];
                }
                IrOp::Intersection2(flat)
            }
            IrOp::Difference2 { base, subtract } => {
                let (real_base, mut flat_sub) = match &self.nodes[base.0 as usize].op {
                    IrOp::Difference2 {
                        base: inner_base,
                        subtract: inner_sub,
                    } => (*inner_base, inner_sub.clone()),
                    _ => (base, Vec::with_capacity(subtract.len())),
                };
                for id in subtract {
                    match &self.nodes[id.0 as usize].op {
                        IrOp::Union2(inner) => flat_sub.extend_from_slice(inner),
                        _ => flat_sub.push(id),
                    }
                }
                flat_sub.sort_by_key(|&id| self.hash_of(id));
                flat_sub.dedup();
                if flat_sub.is_empty() {
                    self.dedup_hits += 1;
                    return real_base;
                }
                IrOp::Difference2 {
                    base: real_base,
                    subtract: flat_sub,
                }
            }
            other => other,
        };

        let hash = op.compute_hash(|id| self.hash_of(id));
        if let Some(&existing) = self.by_hash.get(&hash) {
            self.dedup_hits += 1;
            return existing;
        }

        let id = NodeId(self.nodes.len() as u32);
        self.nodes.push(IrNode { id, hash, op });
        self.by_hash.insert(hash, id);
        id
    }

    // --- Helper ergonomici per l'Evaluator (M-08) ---

    pub fn shape2(&mut self, r: forma_geom2::Region) -> NodeId {
        self.intern(IrOp::Shape2(r))
    }

    pub fn union2(&mut self, c: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Union2(c))
    }

    pub fn intersection2(&mut self, c: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Intersection2(c))
    }

    pub fn difference2(&mut self, base: NodeId, subtract: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Difference2 { base, subtract })
    }

    pub fn box3(&mut self, x: f64, y: f64, z: f64, center: bool) -> NodeId {
        self.intern(IrOp::Box { x, y, z, center })
    }

    pub fn cylinder(
        &mut self,
        r_bottom: f64,
        r_top: f64,
        h: f64,
        segments: u32,
        center: bool,
    ) -> NodeId {
        self.intern(IrOp::Cylinder {
            r_bottom,
            r_top,
            h,
            segments,
            center,
        })
    }

    pub fn sphere(&mut self, r: f64, segments: u32) -> NodeId {
        self.intern(IrOp::Sphere { r, segments })
    }

    pub fn union(&mut self, children: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Union(children))
    }

    pub fn difference(&mut self, base: NodeId, subtract: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Difference { base, subtract })
    }

    pub fn intersection(&mut self, children: Vec<NodeId>) -> NodeId {
        self.intern(IrOp::Intersection(children))
    }

    pub fn transform(&mut self, child: NodeId, matrix: Mat4) -> NodeId {
        self.intern(IrOp::Transform { child, matrix })
    }
}

/// Output serializzabile della valutazione di un modulo Forma, pronto per il kernel (M-07) e l'exporter (M-11).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrArtifact {
    pub name: String,
    pub root: NodeId,
    pub root_hash: IrHash,
    pub nodes: Vec<IrNode>,
}

impl IrArtifact {
    /// Versione compatta: SOLO per chi valuta `nodes` da soli. `root` e gli id sono rimappati e
    /// NON sono più validi sull'arena originale.
    ///
    /// Costruisce l'artefatto con i soli nodi raggiungibili da `root`.
    ///
    /// L'arena contiene i nodi di *tutti* gli artefatti del modulo: copiarla intera in ogni
    /// artefatto costa O(artefatti × nodi). Qui si tengono solo i nodi raggiungibili,
    /// nell'ordine originale (quindi figli sempre prima dei genitori) e con `NodeId`
    /// rinumerati in modo denso; `root` è rimappato di conseguenza. Gli `IrHash` non cambiano,
    /// perciò cache e `root_hash` restano validi.
    pub fn from_arena_compact(name: impl Into<String>, arena: &IrArena, root: NodeId) -> Self {
        let mut reachable = vec![false; arena.nodes().len()];
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            if std::mem::replace(&mut reachable[id.0 as usize], true) {
                continue;
            }
            arena.get(id).op.for_each_child(|c| stack.push(c));
        }

        let mut remap = vec![u32::MAX; reachable.len()];
        let mut nodes = Vec::new();
        for node in arena.nodes() {
            if !reachable[node.id.0 as usize] {
                continue;
            }
            let new_id = NodeId(nodes.len() as u32);
            remap[node.id.0 as usize] = new_id.0;
            let mut n = node.clone();
            n.id = new_id;
            n.op.map_children(|c| NodeId(remap[c.0 as usize]));
            nodes.push(n);
        }

        Self {
            name: name.into(),
            root: NodeId(remap[root.0 as usize]),
            root_hash: arena.hash_of(root),
            nodes,
        }
    }

    /// Copia l'intera arena, `root` invariato (comportamento storico): `root` resta un id valido
    /// per l'arena originale.
    pub fn from_arena(name: impl Into<String>, arena: &IrArena, root: NodeId) -> Self {
        Self {
            name: name.into(),
            root,
            root_hash: arena.hash_of(root),
            nodes: arena.nodes().to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artifact_keeps_only_reachable_nodes_and_remaps_ids() {
        let mut a = IrArena::new();
        let _unused = a.box3(1.0, 1.0, 1.0, false);
        let b = a.box3(2.0, 2.0, 2.0, true);
        let c = a.cylinder(1.0, 1.0, 3.0, 12, true);
        let _unused2 = a.sphere(5.0, 8);
        let d = a.difference(b, vec![c]);
        let t = a.transform(d, Mat4::translation(1.0, 0.0, 0.0));

        let full = IrArtifact::from_arena("p", &a, t);
        let lean = IrArtifact::from_arena_compact("p", &a, t);
        assert_eq!(full.nodes.len(), a.nodes().len());
        assert_eq!(lean.nodes.len(), 4); // box, cylinder, difference, transform
        assert_eq!(lean.root_hash, full.root_hash);
        assert_eq!(lean.nodes[lean.root.0 as usize].hash, lean.root_hash);
        // ids densi, figli prima dei genitori, hash invariati
        for (i, n) in lean.nodes.iter().enumerate() {
            assert_eq!(n.id.0 as usize, i);
            n.op.for_each_child(|c| assert!((c.0 as usize) < i));
        }
        // gli hash ricalcolati dai figli rimappati coincidono con quelli memorizzati
        for n in &lean.nodes {
            let h = n.op.compute_hash(|c| lean.nodes[c.0 as usize].hash);
            assert_eq!(h, n.hash);
        }
    }
}
