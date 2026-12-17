# RFC A6: conversione implicita da campo a solido

**Stato:** accettata e implementata il 17 dicembre 2026 (D-49). Nessun builtin nuovo, nessun tipo `Shape` (D-20).

## Perché

Nel corpus `field_to_solid` compare 23 volte in 23 file (1.195 token). Quasi sempre serve solo al confine della `part`, di un `let ...: Solid`, di un operatore booleano misto (`Solid + Field`) o di un parametro `Solid`.

## Regole

1. **Solo `Field -> Solid`:** dove è atteso un `Solid` (ritorno di `part`, annotazione `: Solid`, parametro `Solid` di un builtin o funzione, operando misto `Solid + Field` / `Solid - Field`), un `Field` è convertito automaticamente con le impostazioni predefinite (`resolve_field_solid`).
2. **Mai il contrario:** un `Solid` non si converte mai implicitamente in `Field`; per quello resta `field_from_solid`.
3. **`field_to_solid` resta:** necessario quando si passano opzioni esplicite (`cell:`, `quality:`, `detail:`).
