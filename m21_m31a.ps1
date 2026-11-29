$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
$root = (Get-Location).Path
$store = @{}
function Load($rel) {
    $p = Join-Path $root $rel
    if (-not $store.ContainsKey($p)) {
        $raw = [System.IO.File]::ReadAllText($p, $utf8)
        $store[$p] = @{ text = $raw.Replace("`r`n", "`n"); crlf = $raw.Contains("`r`n") }
    }
    return $store[$p]
}
function Patch($rel, $old, $new, [switch]$Optional) {
    $f = Load $rel
    $old = $old.Replace("`r`n", "`n"); $new = $new.Replace("`r`n", "`n")
    $i = $f.text.IndexOf($old, [System.StringComparison]::Ordinal)
    if ($i -lt 0) { if ($Optional) { Write-Host "salta (non trovato): $($old.Substring(0, [Math]::Min(60, $old.Length)))"; return }; throw "[$rel] blocco non trovato:`n$old" }
    if ($f.text.IndexOf($old, $i + 1, [System.StringComparison]::Ordinal) -ge 0) { throw "[$rel] blocco non univoco:`n$old" }
    $f.text = $f.text.Substring(0, $i) + $new + $f.text.Substring($i + $old.Length)
    Write-Host "ok   $rel"
}

# ---------- mesh.rs: append di refine + test ----------
$mesh = Load 'crates\forma-kernel\src\mesh.rs'
if ($mesh.text.Contains('pub fn refine(')) { throw "refine esiste gia'" }
$add = @'

/// Passate massime di `Mesh::refine` (ogni passata dimezza al meglio gli spigoli lunghi).
const REFINE_MAX_PASSES: usize = 32;

impl Mesh {
    /// Suddivide gli spigoli piu' lunghi di `max_edge` mm nel punto medio esatto (M-31a).
    /// Conforme (il punto medio e' condiviso fra i triangoli adiacenti), deterministica,
    /// geometricamente un'identita'. Ogni triangolo figlio eredita la regione del padre.
    pub fn refine(&mut self, max_edge: f64, max_triangles: usize) -> Result<(), String> {
        if !(max_edge.is_finite() && max_edge > 0.0) {
            return Err("`max_edge` must be finite and > 0".to_string());
        }
        for _ in 0..REFINE_MAX_PASSES {
            if !self.refine_pass(max_edge, max_triangles)? {
                return Ok(());
            }
        }
        Err("`max_edge` is too small: refinement did not converge".to_string())
    }

    fn refine_pass(&mut self, max_edge: f64, max_triangles: usize) -> Result<bool, String> {
        let colored = self.has_regions();
        let limit2 = max_edge * max_edge;
        let mut mids: HashMap<(u32, u32), u32> = HashMap::new();
        let mut verts = self.vertices.clone();
        let mut tris: Vec<[u32; 3]> = Vec::with_capacity(self.triangles.len());
        let mut regs: Vec<u32> = Vec::new();
        let mut changed = false;
        for (ti, &t) in self.triangles.iter().enumerate() {
            let mut split = [false; 3];
            for k in 0..3 {
                let a = self.vertices[t[k] as usize];
                let b = self.vertices[t[(k + 1) % 3] as usize];
                let d = b.sub(a);
                split[k] = d.dot(d) > limit2;
            }
            let n = split.iter().filter(|s| **s).count();
            let region = self.region_of(ti);
            if n == 0 {
                tris.push(t);
                if colored {
                    regs.push(region);
                }
                continue;
            }
            changed = true;
            let mut m = [0u32; 3];
            for k in 0..3 {
                if split[k] {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    let key = (a.min(b), a.max(b));
                    m[k] = *mids.entry(key).or_insert_with(|| {
                        let pa = self.vertices[a as usize];
                        let pb = self.vertices[b as usize];
                        verts.push(pa.add(pb).scale(0.5));
                        (verts.len() - 1) as u32
                    });
                }
            }
            let out: Vec<[u32; 3]> = match n {
                3 => {
                    let (a, b, c) = (t[0], t[1], t[2]);
                    vec![
                        [a, m[0], m[2]],
                        [m[0], b, m[1]],
                        [m[2], m[1], c],
                        [m[0], m[1], m[2]],
                    ]
                }
                1 => {
                    let k = (0..3).find(|&k| split[k]).unwrap_or(0);
                    let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                    vec![[a, m[k], c], [m[k], b, c]]
                }
                _ => {
                    // due spigoli divisi: ruota in modo che quello intero sia ca
                    let k = (0..3).find(|&k| !split[k]).unwrap_or(0);
                    let kk = (k + 1) % 3;
                    let (a, b, c) = (t[kk], t[(kk + 1) % 3], t[(kk + 2) % 3]);
                    let (mab, mbc) = (m[kk], m[(kk + 1) % 3]);
                    let pa = verts[a as usize];
                    let pc = verts[c as usize];
                    let pab = verts[mab as usize];
                    let pbc = verts[mbc as usize];
                    let d1 = pbc.sub(pa);
                    let d2 = pc.sub(pab);
                    let mut v = vec![[mab, b, mbc]];
                    if d1.dot(d1) <= d2.dot(d2) {
                        v.push([a, mab, mbc]);
                        v.push([a, mbc, c]);
                    } else {
                        v.push([a, mab, c]);
                        v.push([mab, mbc, c]);
                    }
                    v
                }
            };
            for o in out {
                tris.push(o);
                if colored {
                    regs.push(region);
                }
            }
            if tris.len() > max_triangles {
                return Err(format!(
                    "refinement exceeds the limit of {max_triangles} triangles: raise `max_edge`"
                ));
            }
        }
        if changed {
            self.vertices = verts;
            self.triangles = tris;
            self.regions = regs;
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod refine_tests {
    use super::*;

    fn cube() -> Mesh {
        let v = |x, y, z| Vec3::new(x, y, z);
        Mesh::new(
            vec![
                v(0.0, 0.0, 0.0),
                v(1.0, 0.0, 0.0),
                v(1.0, 1.0, 0.0),
                v(0.0, 1.0, 0.0),
                v(0.0, 0.0, 1.0),
                v(1.0, 0.0, 1.0),
                v(1.0, 1.0, 1.0),
                v(0.0, 1.0, 1.0),
            ],
            vec![
                [0, 2, 1],
                [0, 3, 2],
                [4, 5, 6],
                [4, 6, 7],
                [0, 1, 5],
                [0, 5, 4],
                [3, 7, 6],
                [3, 6, 2],
                [0, 4, 7],
                [0, 7, 3],
                [1, 2, 6],
                [1, 6, 5],
            ],
        )
    }

    fn longest_edge(m: &Mesh) -> f64 {
        let mut best = 0.0_f64;
        for t in &m.triangles {
            for k in 0..3 {
                let a = m.vertices[t[k] as usize];
                let b = m.vertices[t[(k + 1) % 3] as usize];
                best = best.max(b.sub(a).length());
            }
        }
        best
    }

    #[test]
    fn refine_keeps_volume_and_validity() {
        let mut m = cube();
        assert!(m.check_manifold().is_valid_solid());
        let v0 = m.signed_volume_mm3();
        m.refine(0.3, 1_000_000).unwrap();
        assert!(m.triangles.len() > 12);
        assert!(m.check_manifold().is_valid_solid());
        assert!((m.signed_volume_mm3() - v0).abs() < 1e-9);
        assert!(longest_edge(&m) <= 0.3 * (1.0 + 1e-9));
    }

    #[test]
    fn refine_is_deterministic() {
        let mut a = cube();
        let mut b = cube();
        a.refine(0.4, 1_000_000).unwrap();
        b.refine(0.4, 1_000_000).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn refine_is_a_no_op_when_edges_are_short() {
        let mut m = cube();
        let before = m.clone();
        m.refine(10.0, 1_000_000).unwrap();
        assert_eq!(m, before);
    }

    #[test]
    fn refine_inherits_regions() {
        let mut m = cube();
        m.regions = (0..12).map(|i| if i < 2 { 7 } else { 9 }).collect();
        m.refine(0.5, 1_000_000).unwrap();
        assert_eq!(m.regions.len(), m.triangles.len());
        assert!(m.regions.iter().all(|&r| r == 7 || r == 9));
        let area7 = m.area_of_region(7);
        assert!((area7 - 1.0).abs() < 1e-9, "{area7}");
    }

    #[test]
    fn refine_reports_limits() {
        let mut m = cube();
        assert!(m.refine(0.01, 100).unwrap_err().contains("limit"));
        let mut m = cube();
        assert!(m.refine(0.0, 100).is_err());
        assert!(m.refine(f64::NAN, 100).is_err());
    }
}
'@
$mesh.text = $mesh.text.TrimEnd("`n") + "`n" + $add.Replace("`r`n", "`n")
Write-Host "ok   mesh.rs (refine)"

# ---------- STATUS ----------
$st = 'docs\STATUS.md'
Patch $st 'E2001, E3001,' 'E2001, E2040, E2041, E3001,'
Patch $st 'E5313, E5315, E5330,' 'E5313, E5315, E5320, E5330,'
Patch $st 'Mancano ancora fixture per `E2040`, `E2041`, `E9004`, `E5402`.' 'Senza fixture per scelta o in attesa: `E9004` (timeout, dipende dal tempo), `E5402` (da verificare), `E4030` (rete di sicurezza dietro `E5313`, raggiungibile solo con `FORMA_BIND_ENFORCE=0`), `E9910` (nessun builtin non implementato, coperto da `sync_test.rs`). `E5330` ha la fixture: non era morto.'
Patch $st '`E5320` (il messaggio contiene l''errore dell''OS, dipende dalla lingua), ' '' -Optional
Patch $st 'voci ancora mai emesse da verificare dopo la correzione, candidati `E4030`, `E5320`, `E5330`, `E9910`, `W3001`, `W5401`' 'il test inverso e'' verde con lo scanner corretto' -Optional
Patch $st '| M-31 | `refine`/`subdivide`, `smooth`, `simplify`, `remesh` (parte da uno spike M-31a) | P2 | TODO |' '| M-31 | `refine`/`subdivide`, `smooth`, `simplify`, `remesh` (parte da uno spike M-31a) | P2 | WIP: M-31a1 fatto: `Mesh::refine(max_edge, max_triangles)` in `forma-kernel/src/mesh.rs` (suddivisione conforme per passate, punto medio esatto, regioni ereditate; test `refine_*`). Non ancora cablato: mancano nodo IR, backend, builtin `refine`, registro, `param_effects`, ricetta. `smooth`, `simplify`, `remesh` TODO |'

foreach ($p in @($store.Keys)) {
    $f = $store[$p]; $t = $f.text
    if ($f.crlf) { $t = $t.Replace("`n", "`r`n") }
    [System.IO.File]::WriteAllText($p, $t, $utf8)
}
Write-Host "Fatto."