# Stato del progetto

## Sloth Studio: rifinitura interfaccia
- Barra viewport raggruppata e centrata, con stato attivo per wireframe e sezione.
- Barra di avanzamento durante la compilazione e indicatore di stato.
- Conteggio separato di errori e avvisi; «Correggi tutto» solo se applicabile.
- Testi prima fissi ora tradotti (IT/EN).
- Rifiniture a rail, schede, ricerca comandi e finestre strette.

## Sloth Studio: affidabilità
- Recupero delle bozze non salvate e conferma alla chiusura della finestra.
- Apertura del file `.sloth` passato all’avvio (Windows e Linux).
- La cronologia di annullamento riparte a ogni cambio di file.
- Tema, lingua, modalità e cartella vengono ricordati.
- Pannello Parametri e avvisi della vista 3D tradotti (IT/EN).

## Sloth Studio: editor e diagnostica
- Errori e avvisi sottolineati nell’editor, con indicatori a margine.
- Clic su un problema per saltare alla riga.
- Formattazione, migrazione, calibrazione e comandi vista nella palette.
- Elenco dei file recenti e avviso di modifiche esterne.

## Sloth Studio: stampa e modalità Semplice
- Scelta della stampante, con volume di stampa corrispondente nella vista 3D.
- Cursore di sezione limitato alle dimensioni del modello.
- Elenco delle parti con dimensioni e mostra/nascondi.
- Modalità Semplice guidata in tre passi.
## Correzione: «engine worker exited unexpectedly»
- Il worker del motore andava in stack overflow sui modelli complessi; ora lavora su un thread con 256 MB di stack.
- Studio in sviluppo compila il motore con le stesse ottimizzazioni del workspace principale.
