// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

import { en } from './en';
import { it, type MessageKey } from './it';

export type Locale = 'it' | 'en';
export type { MessageKey };

const catalogs: Record<Locale, Record<MessageKey, string>> = { it, en };

export function detectLocale(): Locale {
  if (typeof navigator !== 'undefined' && navigator.language.toLowerCase().startsWith('it')) {
    return 'it';
  }
  return 'en';
}

export function t(locale: Locale, key: MessageKey): string {
  return catalogs[locale][key] ?? en[key] ?? key;
}

export function catalogEntries(locale: Locale): Record<MessageKey, string> {
  return catalogs[locale];
}
