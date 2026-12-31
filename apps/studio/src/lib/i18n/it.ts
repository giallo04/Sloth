// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

export const it = {
  'app.name': 'Sloth Studio',
  'app.menu': 'Menu',
  'app.searchPlaceholder': 'Cerca o esegui comando…',
  'app.export': 'Esporta',
  'app.ready': 'Pronto',
  'app.building': 'Compilazione…',
  'app.buildError': 'Errore di build',
  'app.unsaved': 'Modifiche non salvate',
  'app.noCommands': 'Nessun comando trovato',

  'mode.simple': 'Semplice',
  'mode.code': 'Codice',
  'mode.view': 'Vista',

  'sidebar.files': 'File',
  'sidebar.examples': 'Esempi',
  'sidebar.library': 'Libreria',
  'sidebar.help': 'Guida',

  'panel.parameters': 'Parametri',
  'panel.inspect': 'Ispeziona',
  'panel.printability': 'Stampabilità',
  'panel.problems': 'Problemi',
  'panel.emptyProblems': 'Nessun problema rilevato.',
  'panel.toggleProblems': 'Apri o chiudi il pannello Problemi',

  'viewport.views': 'Viste',
  'viewport.section': 'Sezione',
  'viewport.measure': 'Misura',
  'viewport.rebuild': 'Ricompila',

  'cmd.group.file': 'File',
  'cmd.group.view': 'Vista',
  'cmd.group.build': 'Compilazione',
  'cmd.group.settings': 'Impostazioni',

  'cmd.build': 'Compila modello',
  'cmd.export': 'Esporta per la stampa',
  'cmd.modeSimple': 'Modalità Semplice',
  'cmd.modeCode': 'Modalità Codice',
  'cmd.modeView': 'Modalità Vista',
  'cmd.toggleProblems': 'Mostra/nascondi Problemi',
  'cmd.toggleTheme': 'Cambia tema (chiaro/scuro)',
  'cmd.toggleLang': 'Cambia lingua (IT/EN)',
  'cmd.toggleMotion': 'Riduci animazioni',
  'cmd.openPalette': 'Apri palette comandi',

  'stats.startup': 'Avvio UI',
  'stats.wasmCompiles': 'WASM compilazioni',
  'stats.wasmWarm': 'WASM caldo',
  'stats.front': 'Front-end',
  'stats.globals': 'Globals',
  'stats.parts': 'Parti',
  'stats.total': 'Totale build',
  'stats.yes': 'Sì',
  'stats.no': 'No',
  'stats.warningsErrors': 'Avvisi / Errori',
  'stats.history': 'Cronologia build',

  'dialog.close': 'Chiudi',
  'export.title': 'Esporta per la stampa',
  'export.description': 'Scegli il formato di esportazione. 3MF è consigliato perché conserva i colori.',
  'export.formatLabel': 'Formato',
  'export.confirm': 'Esporta',
} as const;

export type MessageKey = keyof typeof it;
