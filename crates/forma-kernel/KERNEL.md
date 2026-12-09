forma-kernel — Riassunto del modulo (per LLM)
Scopo di questo documento: permettere a un LLM di capire forma-kernel (M-07) senza rileggere ~2000 righe di codice. Basato su lib.rs, mesh.rs, csg.rs, primitives.rs, Cargo.toml. Non visti: bounds.rs e trace.rs (il loro contratto è dedotto dagli usi, vedi §9).
AGGIORNAMENTO (sessione 7): questo documento descrive il solo backend BSP. Il kernel predefinito e' Manifold (orma-kernel-manifold); la CLI accetta solo uto|manifold e uto coincide con manifold, senza ripiego BSP. Il BSP di questo crate resta usato (a) da ield.rs::realize_field_solid_counted per valutare i solidi sorgente dei campi quando il backend non ha una cache propria e (b) nei test. La classificazione E9900/W9900/W9902 (orma-core::open_mesh_code) e' indipendente dal kernel. I paragrafi 9 e 10 sulle estensioni per un backend Manifold sono storici.
1. Ruolo nel sistema
• Trasforma un grafo IR (forma_ir::IrArena, nodi IrOp) in una mesh triangolare (Mesh).
• È il backend geometrico «fallback nativo» (§20 della spec): CSG puro Rust con BSP, senza dipendenze C++.
• Dipendenze: solo forma-ir e serde. Lints dal workspace.
• Il trait GeometryKernel copre piu' backend: questo ("fallback-bsp-rust") e il backend Manifold in orma-kernel-manifold (M-00, implementato, usato da --kernel auto|manifold).
• Consumatori a valle (non in questo crate): forma-eval (istanzia FallbackMeshKernel per artefatto), forma-analysis (DFAM, richiede ordine fisso), forma-export (STL bit-per-bit deterministico), forma-core.
File del crate: lib.rs (trait, kernel, cache, test), mesh.rs (Mesh e topologia), csg.rs (booleane, hull, contatori), primitives.rs (tassellazione), più bounds.rs e trace.rs.
2. API pubblica (re-export in lib.rs)
bounds::{analytic_bounds, BoundsMemo}, csg::counters::CsgCounters, mesh::{Aabb, ManifoldCheck, Mesh, MeshStats, Vec3}, più KernelError, GeometryKernel, FrozenCache, KernelStats, FallbackMeshKernel. Moduli pubblici: bounds, csg, mesh, primitives, trace.
KernelError
• InvalidDimensions(&'static str) — primitiva con dimensioni non valide (da validate_primitive).
• UnsupportedOp(&'static str) — op IR non gestita (nome da unsupported_name), es. Fillet.
• NonManifoldResult(ManifoldCheck) — definito e con Display, ma non emesso in lib.rs.
Trait GeometryKernel
fn backend_name(&self) -> &'static str;
fn evaluate(&mut self, arena: &IrArena, root: NodeId) -> Result<Arc<Mesh>, KernelError>;
fn evaluate_owned(&mut self, arena, root) -> Result<Mesh, KernelError>; // default: Arc::try_unwrap o clone
La mesh restituita è condivisa (Arc): nessuna copia se in cache. evaluate_owned serve a chi muta (place_on_bed_centered, canonicalize).
FrozenCache
Arc<HashMap<IrHash, Arc<Mesh>>> di sola lettura, Clone, condivisibile tra thread. Chiave = IrHash (BLAKE3, stabile tra arene clonate; il NodeId no). Metodi pubblici: len, is_empty. Il campo interno è privato al crate (.0).
KernelStats (deterministico, indipendente dal tempo)
cache_hits, frozen_hits, cache_misses, bounds_skips, csg: CsgCounters.
FallbackMeshKernel
• Stato: base: FrozenCache, cache: HashMap<IrHash, Arc<Mesh>> (overlay privato), bounds: BoundsMemo, contatori pubblici.
• new(), with_frozen(base), freeze(self) -> FrozenCache (fonde base + overlay; se overlay vuoto restituisce la base), stats(), analytic_bounds(arena, id) -> Result<Option<Aabb>, _>.
• Pattern per artefatti (M-20): valuta i globali con un kernel → freeze() → un kernel per artefatto con with_frozen(frozen.clone()), su un clone dell'arena. Le mesh condivise si ritrovano per IrHash.
3. Valutazione dei nodi (eval_node)
Ordine: (1) overlay cache → cache_hits; (2) base → frozen_hits; (3) miss → cache_misses e calcolo. Il risultato viene inserito nell'overlay. Ricorsione sui figli.
IrOp
Comportamento
Box/Cylinder/Sphere/Torus
validate_primitive poi tessellate_*
Transform{child, matrix}
clona la mesh figlia e applica Mesh::transform
Union(children)
valuta tutti, csg_union_many
Difference{base, subtract}
per ogni cutter: bbox analitico; se non tocca la base (bbox base vs bbox cutter espanso di 1e-3) → bounds_skips += 1 e non viene nemmeno valutato/tassellato. Se nessun cutter rilevante: ritorna la stessa Arc della base (nessuna copia). Altrimenti csg_difference_many
Intersection(children)
vuoto → mesh vuota (senza inserire in cache). Se i bbox analitici sono disgiunti → mesh vuota + bounds_skips. Altrimenti catena di csg_intersection
Hull(children)
csg_hull sull'unione dei vertici
altro
UnsupportedOp
Nota: gli errori (dimensioni, op non supportate) devono restare identici tra percorso analitico (analytic_bounds) e percorso mesh; c'è un test che lo verifica.
evaluate avvolge eval_node con trace::Phase("kernel.evaluate") e accumula i delta dei contatori CSG thread-local in self.csg.
4. Mesh (mesh.rs)
struct Vec3 { x, y, z: f64 }                 // add/sub/scale/dot/cross/length/normalize/transform(&Mat4)
struct Aabb { min, max: Vec3 }               // size, center, intersects (inclusivo)
struct Mesh { vertices: Vec<Vec3>, triangles: Vec<[u32;3]> }
struct ManifoldCheck { is_closed_manifold, boundary_edges, non_manifold_edges }
struct MeshStats { vertex_count, triangle_count, volume_mm3, area_mm2, aabb, manifold }
Convenzioni: coordinate f64 in mm; indici u32; winding antiorario visto dall'esterno (normale uscente). Mat4 è row-major a 16 elementi (a[0..16]) con divisione per w se ≠ 1.
Metodi principali
• transform(&Mat4): applica ai vertici; se il determinante 3×3 è negativo (specchio) inverte il winding (swap(1,2)).
• append(&Mesh): concatena senza saldare.
• weld_vertices(eps): salda per quantizzazione su griglia (round(v/eps)), scarta triangoli degeneri.
• stitch_t_junctions(eps): fino a 4 passate; per ogni spigolo cerca vertici interni collineari (entro eps) tramite griglia spaziale adattiva (cella = max(diag/64, 10·eps, 0.05)); spigoli lunghi percorsi a campioni lungo il segmento. Tie-break deterministico (distanza dal centro, poi indice minore). Splitta il triangolo in due.
• check_manifold(): conta spigoli orientati duplicati (non-manifold) e senza controparte opposta (bordo). is_closed_manifold richiede mesh non vuota e 0/0.
• volume_mm3(): divergenza, valore assoluto. area_mm2(), aabb() (vuota → zero), stats().
• place_on_bed_centered(): centro XY del bbox in (0,0), z_min = 0 (posa di default delle part, §13.1).
• debug_topology(label): stampa su stderr (eprintln!), solo diagnostica.
canonicalize() (§10.8) — pipeline deterministica
1.  weld_vertices(1e-5) + stitch_t_junctions(2e-4) in f64.
2.  Quantizza a f32 (round-to-nearest-even) e normalizza -0.0 → +0.0.
3.  Fonde vertici bit-identici.
4.  Ordina i vertici per (z, y, x) con total_cmp; rimappa gli indici.
5.  Riscrive i triangoli: scarta degeneri (area×2 < 2e-12), ruota ciclicamente con indice minimo in testa, sort_unstable + dedup.
6.  Rimuove coppie di facce opposte coincidenti [a,b,c]/[a,c,b].
7.  repair_after_quantization() (privata, max 5 iterazioni finché non è manifold chiusa): stitch T-junction (5e-4); scarta triangoli duplicati su spigolo orientato tenendo il più grande; fonde vertici di bordo < 2e-3 mm (griglia, ordine per indice); chiude cicli di spigoli di bordo con ventagli di triangoli.
⇒ Dopo canonicalize ordine di vertici e triangoli è fisso: è ciò su cui contano STL ed export bit-per-bit. Le booleane da sole non garantiscono mesh chiusa/ordinata: va chiamata canonicalize.
5. CSG (csg.rs)
• Algoritmo: BSP stile csg.js su poligoni; EPS = 1e-5 per la classificazione dei punti rispetto al piano (FRONT/BACK/COPLANAR/SPANNING).
• pick_best_plane: campiona fino a 12 piani candidati (passo n/12), punteggio |front−back| + 4·splits; con ≤4 poligoni usa il primo.
• BspNode: build, invert, clip_polygons, clip_to, all_polygons.
• Broadphase per regioni: prima del BSP, partition_by_regions separa i poligoni «attivi» (il cui AABB tocca una regione di overlap) da quelli «untouched», che passano invariati. Solo gli attivi entrano nel BSP. RegionIndex è una BVH statica deterministica (split mediano sull'asse più lungo, tie-break per indice, foglie ≤4) con any_intersects.
• Funzioni pubbliche:
    ◦ csg_union(a,b), csg_difference(a,b), csg_intersection(a,b): no-op/early return per operandi vuoti o AABB disgiunti (boolean_noops).
    ◦ csg_union_many(&[M: AsRef<Mesh>]): raggruppa operandi mutuamente disgiunti in batch (first-fit nell'ordine di ingresso, con BatchGrid, griglia uniforme) e li unisce con append; poi riduzione ad albero bilanciato con ordine fisso; infine stitch_t_junctions(1e-4).
    ◦ csg_difference_many(base: Mesh, &[M]): scarta cutter vuoti o fuori dal bbox base (cutters_skipped), raggruppa i cutter disgiunti in batch (un solo BSP per batch, con regioni = AABB dei cutter), poi stitch_t_junctions(1e-4).
    ◦ csg_hull(&[M]): unisce nuvola di punti, weld(1e-5), poi quickhull incrementale (simplex iniziale da estremi, soglie 1e-12/1e-6, visibilità 1e-6; l'orizzonte viene ordinato perché HashMap ha ordine casuale). Poi raggruppa facce coplanari (normali dot > 0.99999, |Δw| < 1e-4) e ritriangola ogni gruppo da un baricentro. Meno di 4 punti o degenere → mesh vuota.
• polygons_to_mesh fa fan-triangulation e weld_vertices(1e-5).
• Contatori (csg::counters): thread-local (Cell), quindi senza lock e senza interferenza tra job paralleli. Campi: booleans, boolean_noops, cutters_skipped, plane_tests, bsp_polygons. snapshot(), since(), accumulate(), bump() (crate-private). Servono per test di regressione sul lavoro, non sul tempo.
6. Primitive (primitives.rs)
Tutte producono mesh 2-manifold con winding uscente.
• tessellate_box(x,y,z,center): 8 vertici, 12 triangoli. center=false → origine nello spigolo minimo.
• tessellate_cylinder(r_bottom, r_top, h, segments, center): segments.max(3); anelli inferiore e superiore + due centri dei tappi. Raggio ≈0 (< 1e-9) = cono: omette le facce degeneri. Con center → z in [−h/2, h/2], altrimenti [0, h]. Vertice 0 a angolo 0 (+X).
• tessellate_sphere(r, segments): slices = segments.max(6), stacks = max(slices/2, 3); poli nord (+Z) e sud, anelli intermedi UV.
• tessellate_torus(major_r, minor_r, major_segs, minor_segs): minimi 6 e 4; asse Z.
• I vertici sono sul cerchio con sin_cos: l'AABB analitico (bounds.rs) deve coincidere con quello della mesh anche per segmenti dispari (test dedicato).
7. Invarianti e garanzie
1.  Determinismo: nessun ordine di iterazione di HashMap influisce sull'output (hull ordinato, batch first-fit, BVH con tie-break, riduzione ad albero con ordine fisso). Test: due kernel indipendenti → mesh identiche; esecuzione parallela su cache congelata → byte-identica dopo canonicalize.
2.  Cache per IrHash, non per NodeId: valida tra arene clonate.
3.  Condivisione: la stessa mesh viene restituita come Arc (seconda valutazione = Arc::ptr_eq).
4.  Isolamento per artefatto: overlay privato sopra base condivisa in sola lettura.
5.  Early-out analitici: tagli lontani non vengono né tassellati né sottratti (bounds_skips).
6.  Tolleranze (mm): 1e-5 (CSG EPS, weld), 1e-3 (padding AABB), 1e-4 (stitch dopo CSG), 2e-4 / 5e-4 (stitch in canonicalize/repair), 2e-3 (merge vertici di bordo), quantizzazione f32 finale.
8. Test esistenti (in lib.rs)
• milestone_m1_drilled_cube_is_closed_manifold (cubo 20×20×10 con foro r=4: volume ≈ 3497.35 ± 25).
• hull_of_three_cylinders_is_closed_manifold.
• analytic_bounds_match_mesh_aabb_for_primitives_and_transforms, analytic_bounds_difference_is_base_and_intersection_is_upper_bound, analytic_bounds_report_same_errors_as_mesh_kernel.
• far_cutters_cost_no_boolean_and_no_tessellation: 6 tagli lontani → bounds_skips == 6, booleans == 1, cache_misses == 7.
• boolean_work_stays_under_budget: piastra 4×3 fori; soglie PLANE_TEST_BUDGET = 180_000, BSP_POLYGON_BUDGET = 1_000, booleans ≤ 1. Taratura con il test #[ignore] boolean_work_report (+~25% margine).
• evaluation_is_deterministic_and_shares_cache_by_hash (freeze + arena clonata con NodeId sfasati: cache_misses == 0, frozen_hits == 1).
• parallel_artifacts_over_frozen_cache_are_byte_identical (4 thread).
• k_operand_union_of_overlapping_solids_is_closed_manifold (5 box, volume 1360, booleans ≤ 4).
9. Cose non viste / da verificare
• bounds.rs: espone analytic_bounds, BoundsMemo::bounds(arena, id) -> Result<Option<Aabb>, KernelError> (None = vuoto), expand, intersect_aabb, union_aabb, validate_primitive, unsupported_name. Semantica dedotta: bbox analitico esatto per primitive/transform/union; per Difference = bbox della base; per Intersection = limite superiore (intersezione dei bbox).
• trace.rs: Phase::new(&str), guardia RAII per il tracing.
• Non è chiaro dove NonManifoldResult dovrebbe essere emesso (oggi non lo è).
10. Osservazioni utili per chi modifica o aggiunge un backend (es. Manifold, M-00)
• Il trait copre solo backend_name/evaluate/evaluate_owned. Mancano nel trait: freeze, with_frozen, stats, analytic_bounds. FrozenCache ha il campo privato e lo costruisce solo FallbackMeshKernel::freeze. Un backend Manifold dovrebbe o implementare una propria cache o richiedere l'estensione del trait/di FrozenCache (es. renderlo generico o spostarlo in un modulo cache).
• CsgCounters è thread-local e alimentato solo dal BSP: un backend Manifold non lo aggiorna, quindi i test sul budget di lavoro (plane_tests, bsp_polygons) valgono solo per il fallback.
• La mesh restituita non è canonicalizzata: chi chiama (forma-eval/export) deve eseguire canonicalize(). Questo è il punto di convergenza naturale per rendere deterministici entrambi i backend, ma canonicalize può scartare/riparare triangoli; il risultato di Manifold (già 2-manifold) deve restare invariato dopo la canonicalizzazione, da verificare con test di equivalenza.
• Il percorso analytic_bounds + skip dei cutter è indipendente dal backend e riutilizzabile.
• UnsupportedOp oggi copre op come Fillet; il backend Manifold dovrebbe gestirle o restituire lo stesso errore.
• Mesh usa f64, Manifold usa f32/f64 a seconda del binding: attenzione alla conversione e alle tolleranze.
• Piccoli punti di costo osservati: Transform clona sempre la mesh figlia; Intersection con figlio unico clona; RegionIndex::build clona boxes ad ogni livello; Intersection vuota non viene memorizzata in cache.
• Rust: Option::is_none_or richiede ≥ 1.82 (compatibile con la toolchain fissata a 1.89 indicata in STATUS.md).
