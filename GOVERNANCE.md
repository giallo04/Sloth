# Governance di Sloth

## Ruoli

- **Manutentore del progetto (`D-06`):** approva le specifiche, le RFC e i rilasci finché non è istituito un comitato tecnico.
- **Contributori:** propongono modifiche al codice, alla documentazione o nuove RFC tramite pull request.

## Processo decisionale e RFC

1. Ogni modifica alla sintassi, alla semantica o alla superficie dei builtin richiede una RFC basata su [rfcs/0000-template.md](rfcs/0000-template.md).
2. Le proposte sono valutate su semplicità, concisione (misurata sul corpus e sui banchi), assenza di ambiguità e budget dei builtin (`D-21`).
3. Ogni decisione presa o respinta viene registrata in [docs/specs/decisioni.md](docs/specs/decisioni.md) senza rinumerare le voci esistenti.
4. Le modifiche che rompono la compatibilità richiedono una voce nella guida di migrazione e supporto in `sloth fmt --migrate` (`D-01`).

## Risoluzione dei disaccordi e nuovi manutentori

- In caso di disaccordo tecnico sulle RFC prevale la misura empirica su corpus e banchi di resa (`D-22`); la decisione finale spetta al manutentore (`D-06`).
- Nuovi manutentori vengono nominati dal manutentore corrente tra i contributori con storia di revisioni e contributi verificati su almeno due traguardi.
