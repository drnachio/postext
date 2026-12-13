// The player's words in Thai, Lao, Khmer and Myanmar (Burmese) (#2015),
// keyed by the primary language subtag.
import type { ScormWords } from './types.js';

/** Previous, next, contents, position, content. */
const ROWS: Readonly<Record<string, [string, string, string, string, string]>> = {
  th: ['ก่อนหน้า', 'ถัดไป', 'สารบัญ', '{n} จาก {total}', 'เนื้อหา'],
  lo: ['ກ່ອນໜ້າ', 'ຖັດໄປ', 'ສາລະບານ', '{n} ຈາກ {total}', 'ເນື້ອໃນ'],
  km: ['មុន', 'បន្ទាប់', 'មាតិកា', '{n} លើ {total}', 'ខ្លឹមសារ'],
  my: ['ယခင်', 'နောက်တစ်ခု', 'မာတိကာ', '{total} အနက် {n}', 'အကြောင်းအရာ'],
};

export const SEA_SCORM_WORDS: Readonly<Record<string, ScormWords>> = Object.fromEntries(Object.entries(ROWS).map(([k, [previous, next, contents, position, content]]) => [k, { previous, next, contents, position, content }]));
