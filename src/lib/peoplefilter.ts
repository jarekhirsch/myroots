// Advanced filter of the people list: conditions on standard fields, life
// events and custom fields, joined with "and" or "or". The engine tests them
// (`people.filter`, editors only) and answers with the ids of the people.
import { t } from './i18n/index.svelte';
import { fieldLabel } from './format';
import type { CustomGroup, FilterRule } from './types';

export type FieldKind = 'text' | 'date' | 'choice' | 'presence';
/** `suggest`: values offered in a list while typing (names of events). */
export interface FilterField { key: string; label: string; group: string; kind: FieldKind; options?: string[]; suggest?: boolean }

/** Fields of `query::PERSON_FILTER_FIELDS` and the special ones (event, clans, photo). */
const STANDARD: [string, FieldKind][] = [
  ['first_name', 'text'], ['last_name', 'text'], ['maiden_name', 'text'], ['nickname', 'text'],
  ['birth_date', 'date'], ['birth_place', 'text'], ['death_date', 'date'], ['death_place', 'text'], ['death_cause', 'text'],
  ['occupation', 'text'], ['education', 'text'], ['faith', 'text'], ['residence', 'text'],
  ['height', 'text'], ['eye_color', 'text'], ['blood_type', 'text'],
  ['biography', 'text'], ['notes', 'text'], ['research', 'text'],
  ['event', 'text'], ['clans', 'text'], ['photo', 'presence'],
];

/** Fields to filter by: the standard ones, then every custom field of the schema. */
export function filterFields(schema: CustomGroup[]): FilterField[] {
  const std = t('Standard fields');
  const label = (key: string) => (key === 'nickname' ? t('Nickname') : key === 'event' ? t('Event') : fieldLabel(key));
  const out: FilterField[] = STANDARD.map(([key, kind]) => ({ key, label: label(key), group: std, kind, suggest: key === 'event' }));
  for (const g of schema) {
    for (const f of g.fields) {
      const kind: FieldKind = f.type === 'select' && f.options.length ? 'choice' : f.type === 'date' ? 'date' : 'text';
      if (f.name) out.push({ key: `custom:${g.id}/${f.id}`, label: f.name, group: g.name || t('Custom fields'), kind, options: f.options });
    }
  }
  return out;
}

/** Operators for a kind of field, with labels. */
export function operators(kind: FieldKind): [string, string][] {
  const empty: [string, string][] = [['empty', t('is empty')], ['not_empty', t('is not empty')]];
  if (kind === 'presence') return [['not_empty', t('is set')], ['empty', t('is missing')]];
  if (kind === 'date') return [['before', t('before the year')], ['after', t('after the year')], ['contains', t('contains')], ...empty];
  if (kind === 'choice') return [['is', t('is')], ['is_not', t('is not')], ...empty];
  return [['contains', t('contains')], ['is', t('is')], ['is_not', t('is not')], ...empty];
}

/** Whether an operator needs a value. */
export const needsValue = (op: string) => op !== 'empty' && op !== 'not_empty';

/** A rule that does something (a known field, and a value where needed). */
export function ruleActive(r: FilterRule, fields: FilterField[]): boolean {
  return !!r.op && fields.some((f) => f.key === r.field) && (!needsValue(r.op) || !!String(r.value ?? '').trim());
}

/** Rules as the engine takes them (strings only, no value where none is needed). */
export function forEngine(rules: FilterRule[], fields: FilterField[]): FilterRule[] {
  return rules.filter((r) => ruleActive(r, fields)).map((r) => ({ field: r.field, op: r.op, value: needsValue(r.op) ? String(r.value ?? '').trim() : '' }));
}
