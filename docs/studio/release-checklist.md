# Sloth Studio — Lista di controllo rilascio (M7)

Branch: `feat/sloth-studio` (base `main` al commit `675a920`).

## Stato traguardi M0–M7

| Milestone | Stato | Commit |
|---|---|---|
| M0. Fondamenta, worker `sloth-engine`, prototipo Tauri 2 + Svelte 5 + Three.js, baseline | Completata | `ff72ed6` |
| M1. `sloth-protocol` (offset UTF-16, tipi TS), `sloth-ops`, `SourceProvider`, `WorkerPool` | Completata | `b39a162` |
| M2. Design system, token WCAG AA, i18n IT/EN, palette comandi, shell a 3 modalità | Completata | `c33516b` |
| M3. Editor CodeMirror 6, check live, fix singolo (`B1`/`B2`), BOM/CRLF (`B3`), `param` (`B5`) | Completata | `4d6a6c5` |
| M4. `Viewport3D` on-demand, sezioni X/Y/Z, animazione a strati, live build + Annulla | Completata | `dc43513` |
| M5. Pannello Parametri (`--set`), galleria esempi, export reale bloccato su errori | Completata | `cd4192e` |
| M6. Libreria builtin, Guida/MCP, scheda Stampabilità, Stima, Token, Calibrazione, Migra 2.0 | Completata | `3beff67` |
| M7. Configurazione bundle Tauri, workflow `release.yml`, checklist e proposta su `sloth-serve` | Completata | corrente |

## Verifica su macchine pulite (da eseguire prima del tag `v*`)

- [ ] **Windows x64**: installer NSIS per utente (senza privilegi admin), avvio offline, associazione `.sloth`, primo export STL in ≤ 5 clic (S1/S2).
- [ ] **macOS (universal)**: apertura `.dmg`, avvio offline, export STL/3MF.
- [ ] **Linux x64**: avvio AppImage e installazione `.deb` offline, export STL/3MF.
- [ ] **Checksum**: verifica `SHA256SUMS-*.txt` sugli artefatti della bozza di release GitHub.
- [ ] **Parità S6**: verifica byte-per-byte di tutti gli esempi tra `sloth build` e Sloth Studio.

## Avvisi per build iniziali non firmate

- **Windows SmartScreen:** finché non è configurato un certificato Authenticode, Windows può mostrare *Windows protected your PC*; cliccare *More info → Run anyway*.
- **macOS Gatekeeper:** finché non sono impostati `APPLE_SIGNING_IDENTITY` / notarizzazione, macOS può bloccare l'app al primo avvio; usare tasto destro → *Apri* o *Impostazioni → Privacy e sicurezza → Apri comunque*.

## Proposta su `sloth-serve` e `sloth serve`

Come richiesto dalla specifica (§10 M7 e §13), **`sloth-serve` NON è stato rimosso**.
Prima di rimuoverlo si propone di confermare:
1. Parità completa verificata manualmente su Windows, macOS e Linux con l'app desktop impacchettata.
2. Verifica che nessun workflow, script o test esterni dipendano ancora da `sloth-serve`.
3. Decisione finale dell'autore sull'eventuale rimozione di `crates/sloth-serve` e del sottocomando `sloth serve` in una PR dedicata dopo il merge di Sloth 2.0.
