// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import type { MessageKey } from './i18n';

export type CommandGroupKey = 'cmd.group.file' | 'cmd.group.view' | 'cmd.group.build' | 'cmd.group.settings';

export interface CommandDef {
  id: string;
  labelKey: MessageKey;
  groupKey: CommandGroupKey;
  shortcut?: string;
}

export const COMMANDS: readonly CommandDef[] = [
  { id: 'file.new', labelKey: 'file.new', groupKey: 'cmd.group.file' },
  { id: 'file.open', labelKey: 'file.open', groupKey: 'cmd.group.file' },
  { id: 'file.openFolder', labelKey: 'file.openFolder', groupKey: 'cmd.group.file' },
  { id: 'file.save', labelKey: 'file.save', groupKey: 'cmd.group.file' },
  { id: 'build.run', labelKey: 'cmd.build', groupKey: 'cmd.group.build', shortcut: 'Ctrl+Enter' },
  { id: 'file.export', labelKey: 'cmd.export', groupKey: 'cmd.group.file', shortcut: 'Ctrl+E' },
  { id: 'view.mode.simple', labelKey: 'cmd.modeSimple', groupKey: 'cmd.group.view' },
  { id: 'view.mode.code', labelKey: 'cmd.modeCode', groupKey: 'cmd.group.view' },
  { id: 'view.mode.view', labelKey: 'cmd.modeView', groupKey: 'cmd.group.view' },
  { id: 'view.toggleProblems', labelKey: 'cmd.toggleProblems', groupKey: 'cmd.group.view', shortcut: 'Ctrl+J' },
  { id: 'settings.toggleTheme', labelKey: 'cmd.toggleTheme', groupKey: 'cmd.group.settings' },
  { id: 'settings.toggleLang', labelKey: 'cmd.toggleLang', groupKey: 'cmd.group.settings' },
  { id: 'settings.toggleMotion', labelKey: 'cmd.toggleMotion', groupKey: 'cmd.group.settings' },
  { id: 'file.format', labelKey: 'cmd.format', groupKey: 'cmd.group.file', shortcut: 'Shift+Alt+F' },
  { id: 'file.migrate', labelKey: 'cmd.migrate', groupKey: 'cmd.group.file' },
  { id: 'file.calibrate', labelKey: 'cmd.calibrate', groupKey: 'cmd.group.build' },
  { id: 'view.iso', labelKey: 'view.iso', groupKey: 'cmd.group.view' },
  { id: 'view.top', labelKey: 'view.top', groupKey: 'cmd.group.view' },
  { id: 'view.front', labelKey: 'view.front', groupKey: 'cmd.group.view' },
  { id: 'view.wireframe', labelKey: 'view.wireframe', groupKey: 'cmd.group.view' },
  { id: 'view.files', labelKey: 'sidebar.files', groupKey: 'cmd.group.view' },
  { id: 'palette.open', labelKey: 'cmd.openPalette', groupKey: 'cmd.group.view', shortcut: 'Ctrl+K' },
];
