# Verifica 3MF / GLB negli slicer

Verifica **manuale** (M-41): esito da compilare dopo aver aperto i file generati da
`sloth build examples/<file>.sloth --export 3mf,glb`.

| Slicer | Versione | 3MF multi-oggetto | Colori per regione | Nomi materiale | Posizione sul piatto | Note |
| --- | --- | --- | --- | --- | --- | --- |
| Bambu Studio | | | | | | |
| OrcaSlicer | | | | | | |
| PrusaSlicer | | | | | | |

Controlli: (1) una parte per oggetto, separabili; (2) un filamento per colore distinto;
(3) nome materiale mostrato; (4) nessun avviso di mesh non manifold; (5) il GLB si apre in un
visualizzatore web con colori e roughness 0.8.
