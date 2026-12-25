// The binding profiles, measures and words of a cover in 1.x, written for
// the native engine: `bun migration/covers/data.ts` from `rust`.
import { writeFileSync } from 'node:fs';
import { BUILT_IN_BINDING_PROFILES, DEFAULT_BINDING_MEASURES } from '../../../packages/postext/src/defaults/output/production.ts';
import { FOLIO_PAPER_STOCKS } from '../../../packages/postext/src/defaults/output/folio.ts';
import { workIsbnCaption } from '../../../packages/postext/src/production/coverLabels.ts';
import { LATIN_WORK_ISBN } from '../../../packages/postext/src/defaults/text/latinLanguageWords.ts';
import { INDIC_WORK_ISBN } from '../../../packages/postext/src/defaults/text/indicLanguageWords.ts';
import { SEA_WORK_ISBN } from '../../../packages/postext/src/defaults/text/seaLanguageWords.ts';

const languages = ['en', 'es', 'ca', 'fr', 'it', 'el', 'ru', 'uk', 'be', 'bg', 'sr', 'mk', 'de', 'pt', 'ja', 'ko', 'zh', 'ar',
  ...Object.keys(LATIN_WORK_ISBN), ...Object.keys(INDIC_WORK_ISBN), ...Object.keys(SEA_WORK_ISBN)];
const words = Object.fromEntries(languages.map((language) => [language, workIsbnCaption('', language).trim()]));
const papers = Object.fromEntries(Object.entries(FOLIO_PAPER_STOCKS).map(([id, stock]) => [id, { grammage: stock.grammage, bulk: stock.bulk }]));
const data = { measures: DEFAULT_BINDING_MEASURES, profiles: BUILT_IN_BINDING_PROFILES, papers, workIsbn: words };
writeFileSync(new URL('../../crates/engine/data/bindings.json', import.meta.url), `${JSON.stringify(data, null, 1)}\n`);
