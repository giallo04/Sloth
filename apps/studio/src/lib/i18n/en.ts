// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import type { MessageKey } from './it';

export const en: Record<MessageKey, string> = {
  'app.name': 'Sloth Studio',
  'app.menu': 'Menu',
  'app.searchPlaceholder': 'Search or run a command…',
  'app.export': 'Export',
  'app.ready': 'Ready',
  'app.building': 'Building…',
  'app.buildError': 'Build error',
  'app.unsaved': 'Unsaved changes',
  'app.noCommands': 'No commands found',

  'mode.simple': 'Simple',
  'mode.code': 'Code',
  'mode.view': 'View',

  'sidebar.files': 'Files',
  'sidebar.examples': 'Examples',
  'sidebar.library': 'Library',
  'sidebar.help': 'Guide',

  'panel.parameters': 'Parameters',
  'panel.inspect': 'Inspect',
  'panel.printability': 'Printability',
  'panel.problems': 'Problems',
  'panel.emptyProblems': 'No problems found.',
  'panel.toggleProblems': 'Toggle Problems panel',

  'viewport.views': 'Views',
  'viewport.section': 'Section',
  'viewport.measure': 'Measure',
  'viewport.rebuild': 'Rebuild',

  'cmd.group.file': 'File',
  'cmd.group.view': 'View',
  'cmd.group.build': 'Build',
  'cmd.group.settings': 'Settings',

  'cmd.build': 'Build model',
  'cmd.export': 'Export for printing',
  'cmd.modeSimple': 'Simple mode',
  'cmd.modeCode': 'Code mode',
  'cmd.modeView': 'View mode',
  'cmd.toggleProblems': 'Toggle Problems panel',
  'cmd.toggleTheme': 'Toggle theme (light/dark)',
  'cmd.toggleLang': 'Switch language (IT/EN)',
  'cmd.toggleMotion': 'Reduce motion',
  'cmd.openPalette': 'Open command palette',

  'stats.startup': 'UI startup',
  'stats.wasmCompiles': 'WASM compiles',
  'stats.wasmWarm': 'WASM warm',
  'stats.front': 'Front-end',
  'stats.globals': 'Globals',
  'stats.parts': 'Parts',
  'stats.total': 'Build total',
  'stats.yes': 'Yes',
  'stats.no': 'No',
  'stats.warningsErrors': 'Warnings / Errors',
  'stats.history': 'Build history',

  'dialog.close': 'Close',
  'export.title': 'Export for printing',
  'export.description': 'Choose an export format. 3MF is recommended because it keeps colors.',
  'export.formatLabel': 'Format',
  'export.confirm': 'Export',
};
