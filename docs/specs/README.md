# Specifiche

Una specifica per ogni traguardo della [Roadmap](../../Roadmap.md), tutte nel formato a 14 sezioni (riepilogo, storia, persone, perimetro, storie con criteri di accettazione, percorso, regole, dati, messaggi, notifiche, permessi, dipendenze, domande aperte, pronto e completato).

Si parte da qui:

1. [baseline.md](baseline.md): lo stato di partenza **misurato**, con i comandi per riprodurlo.
2. [decisioni.md](decisioni.md): ogni scelta presa o proposta (`D-01`…`D-17`). Le regole delle specifiche rimandano a questi identificatori.
3. Le specifiche, nell'ordine di dipendenza.

| Traguardo | Specifica | Storie (Must) | Criteri | Misura di uscita (da baseline) |
|---|---|---|---|---|
| M0 Fondamenta | [fondamenta.md](fondamenta.md) | 7 (4) | 16 | 20 esecuzioni verdi su 3 sistemi; 0 differenze tra documenti, aiuto e codice |
| M1 Mesh sempre chiuse | [mesh-chiuse.md](mesh-chiuse.md) | 8 (6) | 20 | 0 parti aperte su 73 (oggi 2); 100.000 modelli generati senza mesh difettosa esportata |
| M2 Linguaggio conciso | [linguaggio-conciso.md](linguaggio-conciso.md) | 7 (3) | 19 | −30% di token mediani (oggi 55 cookbook, 1.035 esempi) a geometria identica |
| M3 Alta fedeltà | [alta-fedelta.md](alta-fedelta.md) | 6 (3) | 23 | testa di baseline a 0,2 mm in 60 s e 2 GB; tre banchi di prova con soglie in CI |
| M4 Strumenti per persone e agenti | [strumenti-ispezione-agenti.md](strumenti-ispezione-agenti.md) | 7 (4) | 23 | benchmark pubblico di almeno 30 compiti con miglioramento misurato |
| M5 Standard 2.0 | [standard-2-0.md](standard-2-0.md) | 9 (5) | 28 | un'implementazione di terzi supera la suite di conformità |

**Totale:** 44 storie, 129 criteri di accettazione.

## Ordine di lavoro e dipendenze

```
M0 ──► M1 ──► M3 ──┐
 │      │           ├──► M5
 └──► M2 ──► M4 ────┘
```

- M0 prima di tutto: senza CI affidabile non si misura nessun criterio.
- M1 prima di M3: nessuna nuova superficie senza garanzia di chiusura.
- M2 e M1 possono procedere in parallelo; M4 usa l'uscita di M1 e la grammatica di M2.
- M5 chiude: la specifica descrive il linguaggio quando M2 e M3 sono stabili.

## Stato

| Traguardo | Stato | Ultimo aggiornamento |
|---|---|---|
| M0 | Pronto, in parte fatto (CI corretta, documentazione allineata) | 15 dic 2026 |
| M1 | Pronto per l'implementazione | 15 dic 2026 |
| M2 | Pronto (fase A); fase B dopo RFC | 15 dic 2026 |
| M3 | Pronto (passo 1) | 15 dic 2026 |
| M4 | Pronto | 15 dic 2026 |
| M5 | Pronto (specifica, suite, release) | 15 dic 2026 |

Tutte le specifiche attendono la revisione del manutentore (ultima casella di "Ready for build").

## Come si usa

1. Si sceglie la storia "Must" non completata del traguardo corrente.
2. Ogni criterio di accettazione diventa un test (nome: `<traguardo>_us<NN>_ac<NN>`).
3. A storia completa si spunta in questa pagina e si rieseguono le misure con `scripts/measure_baseline.py`.
4. Un traguardo chiude quando la sua misura di uscita è verde in CI, non quando il codice è scritto.
