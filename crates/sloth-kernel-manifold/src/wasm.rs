// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Ponte verso `manifold.wasm` (wasm32-wasi, API C di Manifold, single-thread).
//!
//! Il modulo importa solo `fd_close`, `fd_seek`, `fd_write` (stdio di libc): li forniamo come
//! stub che falliscono, così non serve nessuna dipendenza WASI e il modulo non può toccare il
//! sistema host.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use wasmtime::{
    Engine, Instance, Linker, Memory, Module, Store, TypedFunc, WasmParams, WasmResults,
};

pub(crate) const WASM_BYTES: &[u8] = include_bytes!("../wasm/manifold.wasm");

/// Il modulo si compila una sola volta per processo (la compilazione Cranelift è costosa);
/// `Module` e `Engine` sono `Send + Sync` e si condividono tra i kernel dei job paralleli.
static COMPILED: OnceLock<Result<(Engine, Module), String>> = OnceLock::new();
static COMPILE_COUNT: AtomicU64 = AtomicU64::new(0);

/// Numero di volte che `manifold.wasm` è stato compilato in questo processo (atteso: 0 o 1).
pub(crate) fn compile_count() -> u64 {
    COMPILE_COUNT.load(Ordering::Relaxed)
}

/// Vero se il modulo WASM è già compilato in questo processo.
pub(crate) fn is_warm() -> bool {
    COMPILED.get().is_some()
}

fn compiled() -> Result<&'static (Engine, Module), String> {
    COMPILED
        .get_or_init(|| {
            COMPILE_COUNT.fetch_add(1, Ordering::Relaxed);
            let engine = Engine::default();
            Module::new(&engine, WASM_BYTES)
                .map(|m| (engine, m))
                .map_err(|e| format!("manifold.wasm: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Operazioni booleane di `ManifoldOpType`.
#[derive(Clone, Copy)]
pub(crate) enum Op {
    Add = 0,
    Subtract = 1,
    Intersect = 2,
}

pub(crate) type Handle = i32;

pub(crate) struct Wasm {
    store: Store<()>,
    instance: Instance,
    memory: Memory,
}

impl Wasm {
    pub(crate) fn new() -> Result<Self, String> {
        let (engine, module) = compiled()?;
        let mut linker: Linker<()> = Linker::new(engine);
        const WASI: &str = "wasi_snapshot_preview1";
        // errno WASI: 8 = EBADF, 70 = ESPIPE
        let e = |e: wasmtime::Error| e.to_string();
        linker
            .func_wrap(WASI, "fd_close", |_fd: i32| -> i32 { 0 })
            .map_err(e)?;
        linker
            .func_wrap(
                WASI,
                "fd_seek",
                |_fd: i32, _off: i64, _wh: i32, _out: i32| -> i32 { 70 },
            )
            .map_err(e)?;
        linker
            .func_wrap(
                WASI,
                "fd_write",
                |_fd: i32, _iov: i32, _n: i32, _out: i32| -> i32 { 8 },
            )
            .map_err(e)?;
        let mut store = Store::new(engine, ());
        let instance = linker.instantiate(&mut store, module).map_err(e)?;
        let memory = instance
            .get_memory(&mut store, "memory")
            .ok_or("manifold.wasm non esporta `memory`")?;
        let mut w = Self {
            store,
            instance,
            memory,
        };
        // Modulo "reactor": va inizializzato prima di ogni altra chiamata.
        w.call::<(), ()>("_initialize", ())?;
        Ok(w)
    }

    fn call<P: WasmParams, R: WasmResults>(&mut self, name: &str, p: P) -> Result<R, String> {
        let f: TypedFunc<P, R> = self
            .instance
            .get_typed_func(&mut self.store, name)
            .map_err(|e| format!("{name}: {e}"))?;
        f.call(&mut self.store, p)
            .map_err(|e| format!("{name}: {e}"))
    }

    fn malloc(&mut self, n: usize) -> Result<i32, String> {
        let p: i32 = self.call("malloc", n as i32)?;
        if p == 0 {
            return Err("malloc: memoria esaurita".into());
        }
        Ok(p)
    }

    fn free(&mut self, p: i32) {
        let _ = self.call::<i32, ()>("free", p);
    }

    fn write(&mut self, ptr: i32, bytes: &[u8]) -> Result<(), String> {
        self.memory
            .write(&mut self.store, ptr as usize, bytes)
            .map_err(|e| e.to_string())
    }

    fn read(&mut self, ptr: i32, len: usize) -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; len];
        self.memory
            .read(&self.store, ptr as usize, &mut buf)
            .map_err(|e| e.to_string())?;
        Ok(buf)
    }

    fn alloc_manifold(&mut self) -> Result<Handle, String> {
        self.call("manifold_alloc_manifold", ())
    }

    /// `0` = nessun errore (`ManifoldError::NoError`).
    pub(crate) fn status(&mut self, h: Handle) -> Result<i32, String> {
        self.call("manifold_status", h)
    }

    pub(crate) fn delete(&mut self, h: Handle) {
        let _ = self.call::<i32, ()>("manifold_delete_manifold", h);
    }

    pub(crate) fn empty(&mut self) -> Result<Handle, String> {
        let mem = self.alloc_manifold()?;
        self.call("manifold_empty", mem)
    }

    /// Importa una mesh indicizzata (f64, nessuna perdita di precisione).
    /// Fallisce se non è una 2-varietà chiusa (lo `status` non è 0).
    ///
    /// Mesh colorata: la regione viaggia come quarta proprietà per vertice (`num_prop = 4`).
    /// I vertici condivisi fra triangoli di regioni diverse vengono duplicati (una riga per
    /// coppia vertice/regione) e Manifold li riunisce per posizione; le booleane propagano la
    /// proprietà, quindi `export_mesh` ritrova la regione di ogni triangolo senza passare dal
    /// BSP. Una mesh senza regioni usa `num_prop = 3` come prima.
    pub(crate) fn import_mesh(&mut self, m: &sloth_kernel::Mesh) -> Result<Handle, String> {
        let colored = m.has_regions();
        let np: usize = if colored { 4 } else { 3 };
        let mut props: Vec<u8>;
        let mut tris: Vec<u8>;
        let (nv, nt);
        if colored {
            // riga = (vertice originale, regione); indici assegnati in ordine di triangolo
            let mut index: HashMap<(u32, u32), u32> = HashMap::new();
            let mut rows: Vec<(u32, u32)> = Vec::new();
            let mut tri_idx: Vec<[u32; 3]> = Vec::with_capacity(m.triangles.len());
            for (ti, t) in m.triangles.iter().enumerate() {
                let r = m.region_of(ti);
                let mut o = [0u32; 3];
                for k in 0..3 {
                    let key = (t[k], r);
                    o[k] = *index.entry(key).or_insert_with(|| {
                        rows.push(key);
                        (rows.len() - 1) as u32
                    });
                }
                tri_idx.push(o);
            }
            nv = rows.len();
            nt = tri_idx.len();
            props = Vec::with_capacity(nv * np * 8);
            for &(vi, r) in &rows {
                let v = m.vertices[vi as usize];
                for c in [v.x, v.y, v.z, f64::from(r)] {
                    props.extend_from_slice(&c.to_le_bytes());
                }
            }
            tris = Vec::with_capacity(nt * 24);
            for t in &tri_idx {
                for &i in t {
                    tris.extend_from_slice(&u64::from(i).to_le_bytes());
                }
            }
        } else {
            nv = m.vertices.len();
            nt = m.triangles.len();
            props = Vec::with_capacity(nv * 24);
            for v in &m.vertices {
                for c in [v.x, v.y, v.z] {
                    props.extend_from_slice(&c.to_le_bytes());
                }
            }
            tris = Vec::with_capacity(nt * 24);
            for t in &m.triangles {
                for &i in t {
                    tris.extend_from_slice(&u64::from(i).to_le_bytes());
                }
            }
        }
        let (pp, tp) = (
            self.malloc(props.len().max(8))?,
            self.malloc(tris.len().max(8))?,
        );
        self.write(pp, &props)?;
        self.write(tp, &tris)?;
        let gl_mem: i32 = self.call("manifold_alloc_meshgl64", ())?;
        let mut gl: i32 = self.call(
            "manifold_meshgl64",
            (gl_mem, pp, nv as i32, np as i32, tp, nt as i32),
        )?;
        // Con le proprieta' i vertici ai confini di regione sono duplicati: se l'API espone
        // `manifold_meshgl64_merge` la si usa per ricucirli per posizione (se manca, o fallisce,
        // si procede con il MeshGL originale: Manifold fa comunque il merge in costruzione).
        let mut merged: Option<i32> = None;
        if colored {
            if let Ok(mem2) = self.call::<(), i32>("manifold_alloc_meshgl64", ()) {
                if let Ok(g2) = self.call::<(i32, i32), i32>("manifold_meshgl64_merge", (mem2, gl))
                {
                    merged = Some(g2);
                }
            }
        }
        let src = merged.unwrap_or(gl);
        let mem = self.alloc_manifold()?;
        let h: Handle = self.call("manifold_of_meshgl64", (mem, src))?;
        // MeshGL64 copia i buffer: si possono liberare subito.
        if let Some(g2) = merged {
            let _ = self.call::<i32, ()>("manifold_delete_meshgl64", g2);
        }
        self.call::<i32, ()>("manifold_delete_meshgl64", gl)?;
        gl = 0;
        let _ = gl;
        self.free(pp);
        self.free(tp);
        let st = self.status(h)?;
        if st != 0 {
            self.delete(h);
            return Err(format!("mesh non valida per Manifold (ManifoldError={st})"));
        }
        Ok(h)
    }

    /// Trasformazione affine; `a` è la matrice 4×4 row-major di `sloth_ir::Mat4`.
    pub(crate) fn transform(&mut self, h: Handle, a: &[f64; 16]) -> Result<Handle, String> {
        if a[12] != 0.0 || a[13] != 0.0 || a[14] != 0.0 || a[15] != 1.0 {
            return Err("trasformazione non affine non supportata da Manifold".into());
        }
        let mem = self.alloc_manifold()?;
        // colonne: asse x, asse y, asse z, traslazione
        self.call(
            "manifold_transform",
            (
                mem, h, a[0], a[4], a[8], a[1], a[5], a[9], a[2], a[6], a[10], a[3], a[7], a[11],
            ),
        )
    }

    /// Copia con un nuovo `originalID` unico (Manifold condensa le facce coplanari).
    pub(crate) fn as_original(&mut self, h: Handle) -> Result<Handle, String> {
        let mem = self.alloc_manifold()?;
        self.call("manifold_as_original", (mem, h))
    }

    /// `originalID` del solido (negativo se non e' un originale, p.es. dopo una booleana).
    pub(crate) fn original_id(&mut self, h: Handle) -> Result<i32, String> {
        self.call("manifold_original_id", h)
    }

    fn vec_of(&mut self, items: &[Handle]) -> Result<i32, String> {
        let raw: i32 = self.call("manifold_alloc_manifold_vec", ())?;
        let v: i32 = self.call("manifold_manifold_empty_vec", raw)?;
        for &h in items {
            self.call::<(i32, i32), ()>("manifold_manifold_vec_push_back", (v, h))?;
        }
        Ok(v)
    }

    pub(crate) fn boolean(&mut self, items: &[Handle], op: Op) -> Result<Handle, String> {
        let v = self.vec_of(items)?;
        let mem = self.alloc_manifold()?;
        let h = self.call("manifold_batch_boolean", (mem, v, op as i32));
        let _ = self.call::<i32, ()>("manifold_delete_manifold_vec", v);
        h
    }

    pub(crate) fn hull(&mut self, items: &[Handle]) -> Result<Handle, String> {
        let v = self.vec_of(items)?;
        let mem = self.alloc_manifold()?;
        let h = self.call("manifold_batch_hull", (mem, v));
        let _ = self.call::<i32, ()>("manifold_delete_manifold_vec", v);
        h
    }

    /// Estrae la mesh (f64) di un solido.
    ///
    /// Regioni, in ordine di priorita': (1) quarta proprieta' per vertice (`num_prop >= 4`),
    /// arrotondata all'intero piu' vicino; (2) per i triangoli ancora a 0, la tabella
    /// `originalID -> regione` letta dai run (M-39b, usata da `paint`). Con `num_prop = 3` e
    /// tabella vuota il percorso e' identico al precedente. Se i vertici sono duplicati per
    /// via delle proprieta', in uscita vengono riuniti per posizione esatta, cosi' la mesh
    /// resta una 2-varieta' chiusa.
    pub(crate) fn export_mesh(
        &mut self,
        h: Handle,
        table: &HashMap<u32, u32>,
    ) -> Result<sloth_kernel::Mesh, String> {
        let gl_mem: i32 = self.call("manifold_alloc_meshgl64", ())?;
        let gl: i32 = self.call("manifold_get_meshgl64", (gl_mem, h))?;
        let np: i32 = self.call("manifold_meshgl64_num_prop", gl)?;
        let nv: i32 = self.call("manifold_meshgl64_num_vert", gl)?;
        let nt: i32 = self.call("manifold_meshgl64_num_tri", gl)?;
        let (np, nv, nt) = (np as usize, nv as usize, nt as usize);
        let props_len = nv * np;
        let pbuf = self.malloc(props_len * 8)?;
        let tbuf = self.malloc(nt * 3 * 8)?;
        let pp: i32 = self.call("manifold_meshgl64_vert_properties", (pbuf, gl))?;
        let tp: i32 = self.call("manifold_meshgl64_tri_verts", (tbuf, gl))?;
        let pbytes = self.read(pp, props_len * 8)?;
        let tbytes = self.read(tp, nt * 3 * 8)?;
        // M-39b: regione per triangolo dai run (`originalID`). Si legge solo se serve una
        // tabella: il percorso senza colore resta identico.
        let mut regions: Vec<u32> = Vec::new();
        if !table.is_empty() {
            let n_idx: i32 = self.call("manifold_meshgl64_run_index_length", gl)?;
            let n_id: i32 = self.call("manifold_meshgl64_run_original_id_length", gl)?;
            let (n_idx, n_id) = (n_idx as usize, n_id as usize);
            if n_id > 0 && n_idx == n_id + 1 {
                let rbuf = self.malloc(n_idx * 8)?;
                let ibuf = self.malloc(n_id * 4)?;
                let rp: i32 = self.call("manifold_meshgl64_run_index", (rbuf, gl))?;
                let ip: i32 = self.call("manifold_meshgl64_run_original_id", (ibuf, gl))?;
                let rbytes = self.read(rp, n_idx * 8)?;
                let ibytes = self.read(ip, n_id * 4)?;
                self.free(rbuf);
                self.free(ibuf);
                let rd = |i: usize| {
                    u64::from_le_bytes(rbytes[i * 8..i * 8 + 8].try_into().expect("8 byte"))
                        as usize
                };
                regions = vec![0u32; nt];
                for r in 0..n_id {
                    let id =
                        u32::from_le_bytes(ibytes[r * 4..r * 4 + 4].try_into().expect("4 byte"));
                    let reg = table.get(&id).copied().unwrap_or(0);
                    let (s, e) = (rd(r) / 3, (rd(r + 1) / 3).min(nt));
                    if reg != 0 && s < e {
                        regions[s..e].fill(reg);
                    }
                }
                if regions.iter().all(|&r| r == 0) {
                    regions.clear();
                }
            }
        }
        self.free(pbuf);
        self.free(tbuf);
        let _ = self.call::<i32, ()>("manifold_delete_meshgl64", gl);

        let f = |b: &[u8]| f64::from_le_bytes(b.try_into().expect("8 byte"));
        let u = |b: &[u8]| u64::from_le_bytes(b.try_into().expect("8 byte")) as u32;
        let raw_tris: Vec<[u32; 3]> = (0..nt)
            .map(|i| {
                let o = i * 24;
                [
                    u(&tbytes[o..o + 8]),
                    u(&tbytes[o + 8..o + 16]),
                    u(&tbytes[o + 16..o + 24]),
                ]
            })
            .collect();

        // (1) regione dalla quarta proprieta': valore del primo vertice del triangolo.
        if np >= 4 {
            let mut from_prop: Vec<u32> = Vec::with_capacity(nt);
            let mut any = false;
            for t in &raw_tris {
                let o = (t[0] as usize * np + 3) * 8;
                let v = f(&pbytes[o..o + 8]).round();
                let r = if v.is_finite() && v >= 1.0 {
                    v as u32
                } else {
                    0
                };
                any |= r != 0;
                from_prop.push(r);
            }
            if any {
                if regions.is_empty() {
                    regions = from_prop;
                } else {
                    for (slot, p) in regions.iter_mut().zip(from_prop) {
                        if p != 0 {
                            *slot = p;
                        }
                    }
                }
            }
        }

        // Vertici: solo le prime tre proprieta'. Con np > 3 le righe duplicate per posizione
        // (confini di regione) si riuniscono, in ordine di prima comparsa (deterministico).
        let pos = |i: usize| {
            let o = i * np * 8;
            sloth_kernel::Vec3::new(
                f(&pbytes[o..o + 8]) + 0.0,
                f(&pbytes[o + 8..o + 16]) + 0.0,
                f(&pbytes[o + 16..o + 24]) + 0.0,
            )
        };
        let (vertices, triangles) = if np > 3 {
            let mut seen: HashMap<[u64; 3], u32> = HashMap::with_capacity(nv);
            let mut remap: Vec<u32> = Vec::with_capacity(nv);
            let mut verts: Vec<sloth_kernel::Vec3> = Vec::with_capacity(nv);
            for i in 0..nv {
                let p = pos(i);
                let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
                let idx = *seen.entry(key).or_insert_with(|| {
                    verts.push(p);
                    (verts.len() - 1) as u32
                });
                remap.push(idx);
            }
            let tris = raw_tris
                .iter()
                .map(|t| {
                    [
                        remap[t[0] as usize],
                        remap[t[1] as usize],
                        remap[t[2] as usize],
                    ]
                })
                .collect();
            (verts, tris)
        } else {
            ((0..nv).map(pos).collect(), raw_tris)
        };
        Ok(sloth_kernel::Mesh {
            vertices,
            triangles,
            regions,
            region_names: Vec::new(),
        })
    }
}
