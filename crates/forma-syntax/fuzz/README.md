# forma-syntax-fuzz

Target `cargo-fuzz` per il lexer (M-02).

## Esecuzione locale

Con nightly (default — usa AddressSanitizer):

    cd crates/forma-syntax/fuzz
    cargo +nightly fuzz run fuzz_lexer -- -max_total_time=300 -dict=lexer.dict

Senza nightly (nessun sanitizer, ma `unsafe_code = "forbid"` rende il rischio
praticamente nullo):

    cd crates/forma-syntax/fuzz
    cargo fuzz run --sanitizer=none fuzz_lexer -- -max_total_time=300 -dict=lexer.dict

5 minuti senza crash = M-02 DONE (come da `STATUS.md`, sprint 1).

## Corpus

Il corpus è in `corpus/` (gitignored). Dopo un run verde, i casi più
interessanti si possono committare come regressione: rimuovi `corpus` da
`.gitignore` e `git add corpus/fuzz_lexer/`. Attualmente non necessario:
il test `fuzz_no_panic` in `tests/lexer.rs` copre 3000 input deterministici
ad ogni `cargo test`.

## Dizionario

`lexer.dict` contiene i token del linguaggio (keyword, unità, operatori,
escape). Passalo sempre con `-dict=lexer.dict`: migliora molto il tasso di
scoperta di bug.

## CI

Il workflow `.github/workflows/fuzz.yml` esegue questo target:
- su `workflow_dispatch` (manuale, con input `max_total_time`);
- su `schedule` (settimanale, domenica 03:00 UTC, 5 minuti).

Non blocca le PR: il fuzz è troppo lento per ogni push.