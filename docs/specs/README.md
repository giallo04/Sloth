# Specifiche

Le specifiche dei traguardi della [Roadmap](../../Roadmap.md) (M3 ne ha due), tutte nel formato a 14 sezioni (riepilogo, storia, persone, perimetro, storie con criteri di accettazione, percorso, regole, dati, messaggi, notifiche, permessi, dipendenze, domande aperte, pronto e completato).

Si parte da qui:

1. [baseline.md](baseline.md): lo stato di partenza **misurato**, con i comandi per riprodurlo.
2. [decisioni.md](decisioni.md): ogni scelta presa o proposta (`D-01`…`D-60`). Le regole delle specifiche rimandano a questi identificatori.
3. [architettura-to-be.md](architettura-to-be.md): il modello di arrivo dei componenti, con il confronto con lo stato attuale.
4. [valutazione-proposte.md](valutazione-proposte.md): la decisione su ogni proposta A/O del 17 dicembre 2026 (dopo di essa sono stati implementati altri punti: vedi `decisioni.md` e `CHANGELOG.md`).
5. Le specifiche, nell'ordine di dipendenza.

| Traguardo | Specifica | Storie (Must) | Criteri | Misura di uscita (da baseline) |
|---|---|---|---|---|
| M0 Fondamenta | [fondamenta.md](fondamenta.md) | 8 (5) | 19 | 20 esecuzioni verdi su 3 sistemi; 0 differenze tra documenti, aiuto e codice |
| M1 Mesh sempre chiuse | [mesh-chiuse.md](mesh-chiuse.md) | 8 (6) | 20 | 0 parti aperte su 73 (oggi 1); 100.000 modelli generati senza mesh difettosa esportata |
| M2 Sintassi 2.0 e operazioni a intento | [linguaggio-conciso.md](linguaggio-conciso.md) | 19 (9) | 69 | −40% di token sulla mediana di ogni dominio, a geometria identica |
| M3 Forme parametriche e superfici | [forme-parametriche.md](forme-parametriche.md); passo 1 in [alta-fedelta.md](alta-fedelta.md) | 12 (6) | 38 | testa di baseline a 0,2 mm in 60 s e 2 GB; B-01, B-02 e B-03 ai token obiettivo |
| M4 Ciclo chiuso e strumenti per persone e agenti | [strumenti-ispezione-agenti.md](strumenti-ispezione-agenti.md) | 12 (7) | 35 | benchmark pubblico di almeno 30 compiti con miglioramento misurato |
| M5 Kit semantici | [kit-semantici.md](kit-semantici.md) | 4 (3) | 13 | banchi agli obiettivi "con il kit" |
| M6 Standard 2.0 | [standard-2-0.md](standard-2-0.md) | 9 (5) | 28 | un'implementazione di terzi supera la suite di conformità |

**Totale:** 72 storie (41 Must), 222 criteri di accettazione.

## Ordine di lavoro e dipendenze

```
M0 ──► M1 ──┐
 │          ├──► M3 ──► M4 ──┐
 └──► M2 ───┘     │          ├──► M6
                  └──► M5 ───┘
```

- M0 prima di tutto: senza CI affidabile non si misura nessun criterio.
- M2 e M1 procedono in parallelo; il meshing adattivo (M3, passo 1) parte appena chiude M1.
- M4 usa la grammatica di M2 e le forme di M3; M5 solo le forme di M3.
- M6 chiude: la specifica descrive il linguaggio quando M2 e M3 sono stabili.

## Stato

| Traguardo | Stato | Ultimo aggiornamento |
|---|---|---|
| M0 | In parte fatto (`sloth serve`, CI, docs) | 17 dic 2026 |
| M1 | In corso (`defect_center` su mesh aperte, scrittura atomica) | 17 dic 2026 |
| M2 | In corso: A1, A2/A3, A4, A5, A6, A8, A9, A11, O1 (rampe `taper`/`twist`, gradiente, `.fillet` variabile), O2, O3, O4 (`.hole`/`.shell`/`.engrave`/`.emboss`), O6, `--card` implementati; misura di uscita (−40%) non raggiunta, ultima misura registrata in [valutazione-proposte.md](valutazione-proposte.md), non rimisurata | 17 dic 2026 |
| M3 | Passo 1 pronto; forme in bozza | 16 dic 2026 |
| M4 | In corso (`sloth inspect`, `sloth docs --grammar gbnf`) | 17 dic 2026 |
| M5 | Bozza; Q1 da risolvere | 16 dic 2026 |
| M6 | Pronto (specifica, suite, release) | 16 dic 2026 |

Tutte le specifiche attendono la revisione del manutentore (ultima casella di "Ready for build").

## Come si usa

1. Si sceglie la storia "Must" non completata del traguardo corrente.
2. Ogni criterio di accettazione diventa un test (nome: `<traguardo>_us<NN>_ac<NN>`).
3. A storia completa si spunta in questa pagina e si rieseguono le misure con `scripts/measure_baseline.py`.
4. Un traguardo chiude quando la sua misura di uscita è verde in CI, non quando il codice è scritto.
