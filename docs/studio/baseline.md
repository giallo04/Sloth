# Sloth Studio — Baseline M0

Misurazioni eseguite il 2026-12-31 sul branch `feat/sloth-studio` (base commit `675a920`).

## Macchina di riferimento

- **CPU:** 11th Gen Intel Core i5-11400 @ 2.60 GHz (6 core / 12 thread)
- **RAM:** 31.9 GB
- **OS:** Windows (WebView2 159.0.4402.78)
- **Toolchain:** `rustc 1.100.0` (2026-11-09), Node `v26.13.1`, npm `11.20.0`

## Dimensione artefatti

| Artefatto | Dimensione |
|---|---|
| `target/release/sloth-engine.exe` (LTO + strip) | 15.84 MB |
| `apps/studio/dist/index.html` | 0.49 kB (0.33 kB gzip) |
| `apps/studio/dist/assets/*.css` | 2.79 kB (1.03 kB gzip) |
| `apps/studio/dist/assets/*.js` | 711.70 kB (185.66 kB gzip) |

## Worker `sloth-engine` su `examples/mech_statue.sloth` (release)

Modello: `MechStatue`, **12 543 triangoli**, ingombro `135.6 × 103.6 × 206.4 mm`, volume `452 500.1 mm³`, 0 errori, 5 avvisi.

### Sessione senza `warmup` separato

| Operazione | Totale (ms) | Front (ms) | Globals (ms) | Parti (ms) | `wasm_compile_count` |
|---|---|---|---|---|---|
| `ping` | — | — | — | — | 0 |
| Build fredda (#1) | 1444.5 | 3.0 | 805.3 | 635.0 | 1 |
| Build calda (#2) | 652.7 | 3.6 | 1.0 | 647.1 | 1 |
| Build calda (#3) | 643.4 | 3.4 | 1.0 | 638.0 | 1 |

### Sessione con `warmup` separato

| Operazione | Totale (ms) | Front (ms) | Globals (ms) | Parti (ms) | `wasm_compile_count` |
|---|---|---|---|---|---|
| `warmup` | 825.1 | — | — | — | 1 |
| Build calda (#1) | 665.5 | 3.4 | 1.1 | 660.3 | 1 |
| Build calda (#2) | 697.5 | 4.7 | 1.3 | 690.0 | 1 |

## Conclusione verifica M0

- La compilazione di `manifold.wasm` (Cranelift) costa **~805–825 ms** per processo worker.
- Con il worker persistente caldo, la seconda build **non ricompila** `manifold.wasm` (`wasm_compile_count` rimane `1`) e risparmia **~804 ms** su ogni build (`globals_ms`: 805.3 ms → 1.0 ms; build totale: 1444.5 ms → 643.4 ms, **2.2× più veloce**).
- Il trasporto mesh usa file GLB scritti atomicamente e letti dal frontend via IPC binario (`tauri::ipc::Response`), mai JSON di vertici.

## Nota sulle dipendenze aggiunte (M0)

- Rust (`crates/sloth-engine`): nessuna nuova dipendenza esterna (riusa `serde`, `serde_json`, `sloth-core`, `sloth-kernel-manifold`).
- Rust (`apps/studio/src-tauri`, workspace separato): `tauri` 2.x, `tauri-build` 2.x, `serde`, `serde_json` (MIT / Apache-2.0).
- Frontend (`apps/studio`): `@tauri-apps/api` 2.13.0, `@tauri-apps/cli` 2.13.1, `@lucide/svelte`, `three` 0.188.0, `@types/three` 0.188.0, `svelte` 5.64.0, `@sveltejs/vite-plugin-svelte` 7.4.0, `vite` 8.4.6, `typescript` 7.1.2 (MIT / Apache-2.0 / ISC).
