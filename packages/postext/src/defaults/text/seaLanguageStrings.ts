// The built-in words of Thai, Lao, Khmer and Myanmar (Burmese) (#2015), one
// table per use, keyed by the primary language subtag as `stringsKeyOf`
// keys a tag. Each table is spread into the one of its use beside the
// languages already there, as the Indic tables of #2014 are.

const NBSP = '\u{00A0}';

type TypeStrings = { name: string; namePlural: string; shortLabel: string; captionPrefix: string };
type Types = { figure: TypeStrings; table: TypeStrings; video: TypeStrings; example: TypeStrings };

/** Name, plural, short label and caption prefix, in that order. */
const t = (name: string, namePlural: string, shortLabel: string, captionPrefix = shortLabel): TypeStrings => ({ name, namePlural, shortLabel, captionPrefix });

/** Figure, table, video and music example. Thai and Lao number a figure
 *  with the ordinal word (ภาพที่ 1.1, ຮູບທີ 1.1), Khmer too (រូបភាពទី ១.១). */
export const SEA_RESOURCE_TYPE_STRINGS: Readonly<Record<string, Types>> = {
  th: { figure: t('ภาพ', 'ภาพ', 'ภาพที่'), table: t('ตาราง', 'ตาราง', 'ตารางที่'), video: t('วิดีโอ', 'วิดีโอ', 'วิดีโอที่'), example: t('ตัวอย่าง', 'ตัวอย่าง', 'ตัวอย่างที่') },
  lo: { figure: t('ຮູບ', 'ຮູບ', 'ຮູບທີ'), table: t('ຕາຕະລາງ', 'ຕາຕະລາງ', 'ຕາຕະລາງທີ'), video: t('ວິດີໂອ', 'ວິດີໂອ', 'ວິດີໂອທີ'), example: t('ຕົວຢ່າງ', 'ຕົວຢ່າງ', 'ຕົວຢ່າງທີ') },
  km: { figure: t('រូបភាព', 'រូបភាព', 'រូបភាពទី'), table: t('តារាង', 'តារាង', 'តារាងទី'), video: t('វីដេអូ', 'វីដេអូ', 'វីដេអូទី'), example: t('ឧទាហរណ៍', 'ឧទាហរណ៍', 'ឧទាហរណ៍ទី') },
  my: { figure: t('ပုံ', 'ပုံများ', 'ပုံ'), table: t('ဇယား', 'ဇယားများ', 'ဇယား'), video: t('ဗီဒီယို', 'ဗီဒီယိုများ', 'ဗီဒီယို'), example: t('ဥပမာ', 'ဥပမာများ', 'ဥပမာ') },
};

/** The mark after a continued table's caption, and the one under a table
 *  that goes on overleaf. */
export const SEA_CONTINUATION_STRINGS: Readonly<Record<string, { continuedSuffix: string; continuesMarker: string }>> = Object.fromEntries(Object.entries({
  th: ['(ต่อ)', 'มีต่อ'], lo: ['(ຕໍ່)', 'ມີຕໍ່'], km: ['(ត)', 'មានត'], my: ['(ဆက်)', 'ဆက်ရန်'],
}).map(([k, [continuedSuffix, continuesMarker]]) => [k, { continuedSuffix, continuesMarker }]));

/** A cross-reference's chapter, section and page, a no-break space after
 *  the word. */
const ref = (chapter: string, section: string, page: string) => ({
  chapter: chapter.replace(' ', NBSP), section: section.replace(' ', NBSP), page: page.replace(' ', NBSP),
});

/** Chapter, section and page of a cross-reference. */
export const SEA_CROSS_REF_STRINGS: Readonly<Record<string, { chapter: string; section: string; page: string }>> = {
  th: ref('บทที่ {n}', 'หัวข้อ {n}', 'หน้า {n}'),
  lo: ref('ບົດທີ {n}', 'ພາກ {n}', 'ໜ້າ {n}'),
  km: ref('ជំពូកទី {n}', 'ផ្នែកទី {n}', 'ទំព័រ {n}'),
  my: ref('အခန်း {n}', 'အပိုင်း {n}', 'စာမျက်နှာ {n}'),
};

/** The see, see also and symbols headings of a back-of-book index. */
export const SEA_INDEX_LABELS: Readonly<Record<string, { see: string; seeAlso: string; symbols: string }>> = Object.fromEntries(Object.entries({
  th: ['ดู', 'ดูเพิ่ม', 'สัญลักษณ์'], lo: ['ເບິ່ງ', 'ເບິ່ງເພີ່ມ', 'ສັນຍາລັກ'], km: ['មើល', 'មើលផងដែរ', 'និមិត្តសញ្ញា'], my: ['ကြည့်ပါ', 'ထပ်မံကြည့်ပါ', 'သင်္ကေတများ'],
}).map(([k, [see, seeAlso, symbols]]) => [k, { see, seeAlso, symbols }]));

/** The title of a bibliography. */
export const SEA_BIBLIOGRAPHY_TITLES: Readonly<Record<string, string>> = {
  th: 'บรรณานุกรม', lo: 'ບັນນານຸກົມ', km: 'គន្ថនិទ្ទេស', my: 'ကျမ်းကိုးစာရင်း',
};
