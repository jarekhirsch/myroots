// Standard GEDCOM event and attribute types under their names in the user's
// language. The GEDCOM import and export (engine, `gedcom.rs`) get this map:
// an event named like one of them is written with its tag ("1 CENS"), any
// other name as "1 EVEN / 2 TYPE <name>". The edit form offers the names of
// person events as suggestions; free text stays allowed.
import { t } from './i18n/index.svelte';

export const EVENT_NAMES = (): Record<string, string> => ({
  BAPM: t('Baptism'), CHR: t('Christening'), CONF: t('Confirmation'), FCOM: t('First communion'), BURI: t('Burial'), CREM: t('Cremation'),
  ADOP: t('Adoption'), BARM: t('Bar mitzvah'), BASM: t('Bat mitzvah'), GRAD: t('Graduation'), RETI: t('Retirement'), EMIG: t('Emigration'),
  IMMI: t('Immigration'), NATU: t('Naturalization'), CENS: t('Census'), RESI: t('Residence'), ORDN: t('Ordination'), PROB: t('Probate'),
  WILL: t('Will'), _MILT: t('Military service'), _MILI: t('Military service'),
  CHRA: t('Adult christening'), BLES: t('Blessing'), TITL: t('Title'), NATI: t('Nationality'), DSCR: t('Physical description'),
  PROP: t('Property'), ENGA: t('Engagement'), MARB: t('Marriage banns'), MARC: t('Marriage contract'), MARL: t('Marriage license'),
  MARS: t('Marriage settlement'), DIVF: t('Divorce filed'),
  BAPL: t('Baptism (LDS)'), CONL: t('Confirmation (LDS)'), INIL: t('Initiatory (LDS)'), ENDL: t('Endowment (LDS)'),
  SLGC: t('Sealing to parents (LDS)'), SLGS: t('Sealing to spouse (LDS)'), _TEMP: t('Temple'), _STAT: t('Status'),
  BIRT: t('Birth'), DEAT: t('Death'), MARR: t('Marriage'),
});

/** Tags offered for a person's life events (birth, death and marriage have their own fields; LDS ordinances last). */
const SUGGESTED = ['BAPM', 'CHR', 'CHRA', 'FCOM', 'CONF', 'BARM', 'BASM', 'BLES', 'ORDN', 'GRAD', 'RETI', 'RESI', 'CENS', 'EMIG', 'IMMI', 'NATU', '_MILT', 'TITL', 'NATI', 'DSCR', 'PROP', 'ADOP', 'ENGA', 'MARB', 'MARC', 'MARL', 'MARS', 'DIVF', 'WILL', 'PROB', 'BURI', 'CREM', 'BAPL', 'CONL', 'INIL', 'ENDL', 'SLGC', 'SLGS'];

/**
 * Suggestions for the name of an event: the standard types, then the other
 * names already used in the tree (`used`, most used first), without repeats.
 */
export function eventSuggestions(used: string[] = []): string[] {
  const names = EVENT_NAMES();
  const seen = new Set<string>();
  const out: string[] = [];
  for (const n of [...SUGGESTED.map((tag) => names[tag]), ...used]) {
    const k = n.trim().toLocaleLowerCase();
    if (!k || seen.has(k)) continue;
    seen.add(k);
    out.push(n.trim());
  }
  return out;
}
