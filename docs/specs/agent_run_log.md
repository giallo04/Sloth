# Agent run log

## Run 1/5 — M0 + M1 (BASE=675a920, branch feat/sloth-2.0-complete)
- Toolchain: rustc/cargo 1.97.1 (apt, /usr/lib/rust-1.97/bin); `rust-toolchain.toml` chiede 1.100.0, non disponibile nel container.
- Ambiente: il volume ha ~17 GB utili; `target/debug` (debuginfo, opt-level 3 sulle dipendenze) ha riempito il disco durante T1 (`No space left on device` compilando `sloth-ir`). Rimossa solo la cache `target/debug/incremental` (NON `cargo clean`) e usato `CARGO_INCREMENTAL=0` da qui in avanti. RISCHIO per T9 (`--workspace`, `--release` con LTO): potrebbe non entrare nello spazio residuo.
- T1 baseline: `check_docs.py` KO preesistente in HEAD: `docs/LLM/agent.md` cita una decisione numero 62 (notazione "62+") che non esiste ancora in decisioni.md. Da gestire in T4 (script check_docs.py), non in T1.
- T1 test: d57_frontend 3/3, d61_field_transform 3/3, m2_us02_units 13/13, m2_us03_at_color 12/12, m2_us05_tables 10/10, sloth-lower 1/1 verdi. `different_vertex_counts_are_resampled` è in `sloth-kernel/tests/loft.rs` (non in sloth-core): da rieseguire.
