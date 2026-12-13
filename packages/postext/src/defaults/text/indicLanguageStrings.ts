// The built-in words of the Indic languages of #2014 (Hindi, Bengali,
// Punjabi, Gujarati, Tamil, Telugu, Kannada, Malayalam), one table per use,
// keyed by the primary language subtag as `stringsKeyOf` keys a tag. Each
// table is spread into the one of its use beside the languages already
// there.

const NBSP = '\u{00A0}';

type TypeStrings = { name: string; namePlural: string; shortLabel: string; captionPrefix: string };
type Types = { figure: TypeStrings; table: TypeStrings; video: TypeStrings; example: TypeStrings };

/** Name, plural, short label and caption prefix, in that order. */
const t = (name: string, namePlural: string, shortLabel: string, captionPrefix = name): TypeStrings => ({ name, namePlural, shortLabel, captionPrefix });

/** Figure, table, video and music example. */
export const INDIC_RESOURCE_TYPE_STRINGS: Readonly<Record<string, Types>> = {
  hi: { figure: t('चित्र', 'चित्र', 'चित्र'), table: t('तालिका', 'तालिकाएँ', 'तालिका'), video: t('वीडियो', 'वीडियो', 'वीडियो'), example: t('उदाहरण', 'उदाहरण', 'उदा.') },
  bn: { figure: t('চিত্র', 'চিত্র', 'চিত্র'), table: t('সারণি', 'সারণি', 'সারণি'), video: t('ভিডিও', 'ভিডিও', 'ভিডিও'), example: t('উদাহরণ', 'উদাহরণ', 'উদা.') },
  pa: { figure: t('ਚਿੱਤਰ', 'ਚਿੱਤਰ', 'ਚਿੱਤਰ'), table: t('ਸਾਰਣੀ', 'ਸਾਰਣੀਆਂ', 'ਸਾਰਣੀ'), video: t('ਵੀਡੀਓ', 'ਵੀਡੀਓ', 'ਵੀਡੀਓ'), example: t('ਉਦਾਹਰਨ', 'ਉਦਾਹਰਨਾਂ', 'ਉਦਾ.') },
  gu: { figure: t('આકૃતિ', 'આકૃતિઓ', 'આકૃતિ'), table: t('કોષ્ટક', 'કોષ્ટકો', 'કોષ્ટક'), video: t('વિડિયો', 'વિડિયો', 'વિડિયો'), example: t('ઉદાહરણ', 'ઉદાહરણો', 'ઉદા.') },
  ta: { figure: t('படம்', 'படங்கள்', 'படம்'), table: t('அட்டவணை', 'அட்டவணைகள்', 'அட்டவணை'), video: t('காணொளி', 'காணொளிகள்', 'காணொளி'), example: t('எடுத்துக்காட்டு', 'எடுத்துக்காட்டுகள்', 'எ.கா.') },
  te: { figure: t('చిత్రం', 'చిత్రాలు', 'చిత్రం'), table: t('పట్టిక', 'పట్టికలు', 'పట్టిక'), video: t('వీడియో', 'వీడియోలు', 'వీడియో'), example: t('ఉదాహరణ', 'ఉదాహరణలు', 'ఉదా.') },
  kn: { figure: t('ಚಿತ್ರ', 'ಚಿತ್ರಗಳು', 'ಚಿತ್ರ'), table: t('ಕೋಷ್ಟಕ', 'ಕೋಷ್ಟಕಗಳು', 'ಕೋಷ್ಟಕ'), video: t('ವಿಡಿಯೋ', 'ವಿಡಿಯೋಗಳು', 'ವಿಡಿಯೋ'), example: t('ಉದಾಹರಣೆ', 'ಉದಾಹರಣೆಗಳು', 'ಉದಾ.') },
  ml: { figure: t('ചിത്രം', 'ചിത്രങ്ങൾ', 'ചിത്രം'), table: t('പട്ടിക', 'പട്ടികകൾ', 'പട്ടിക'), video: t('വീഡിയോ', 'വീഡിയോകൾ', 'വീഡിയോ'), example: t('ഉദാഹരണം', 'ഉദാഹരണങ്ങൾ', 'ഉദാ.') },
};

/** The mark after a continued table's caption, and the one under a table
 *  that goes on overleaf. */
export const INDIC_CONTINUATION_STRINGS: Readonly<Record<string, { continuedSuffix: string; continuesMarker: string }>> = Object.fromEntries(Object.entries({
  hi: ['(जारी)', 'आगे जारी'], bn: ['(চলমান)', 'ক্রমশ'], pa: ['(ਜਾਰੀ)', 'ਜਾਰੀ ਹੈ'], gu: ['(ચાલુ)', 'ચાલુ છે'],
  ta: ['(தொடர்ச்சி)', 'தொடரும்'], te: ['(కొనసాగింపు)', 'కొనసాగుతుంది'], kn: ['(ಮುಂದುವರಿದಿದೆ)', 'ಮುಂದುವರಿಯುವುದು'], ml: ['(തുടർച്ച)', 'തുടരും'],
}).map(([k, [continuedSuffix, continuesMarker]]) => [k, { continuedSuffix, continuesMarker }]));

/** A cross-reference's chapter, section and page, a no-break space after
 *  the word. */
const ref = (chapter: string, section: string, page: string) => ({
  chapter: chapter.replace(' ', NBSP), section: section.replace(' ', NBSP), page: page.replace(' ', NBSP),
});

/** Chapter, section and page of a cross-reference. */
export const INDIC_CROSS_REF_STRINGS: Readonly<Record<string, { chapter: string; section: string; page: string }>> = {
  hi: ref('अध्याय {n}', 'खंड {n}', 'पृ. {n}'),
  bn: ref('অধ্যায় {n}', 'অংশ {n}', 'পৃ. {n}'),
  pa: ref('ਅਧਿਆਇ {n}', 'ਭਾਗ {n}', 'ਪੰਨਾ {n}'),
  gu: ref('પ્રકરણ {n}', 'વિભાગ {n}', 'પૃ. {n}'),
  ta: ref('அத்தியாயம் {n}', 'பிரிவு {n}', 'பக். {n}'),
  te: ref('అధ్యాయం {n}', 'విభాగం {n}', 'పుట {n}'),
  kn: ref('ಅಧ್ಯಾಯ {n}', 'ವಿಭಾಗ {n}', 'ಪುಟ {n}'),
  ml: ref('അധ്യായം {n}', 'ഭാഗം {n}', 'പേജ് {n}'),
};

/** The see, see also and symbols headings of a back-of-book index. */
export const INDIC_INDEX_LABELS: Readonly<Record<string, { see: string; seeAlso: string; symbols: string }>> = Object.fromEntries(Object.entries({
  hi: ['देखें', 'यह भी देखें', 'प्रतीक'], bn: ['দেখুন', 'আরও দেখুন', 'প্রতীক'], pa: ['ਦੇਖੋ', 'ਇਹ ਵੀ ਦੇਖੋ', 'ਚਿੰਨ੍ਹ'], gu: ['જુઓ', 'આ પણ જુઓ', 'ચિહ્નો'],
  ta: ['காண்க', 'மேலும் காண்க', 'குறியீடுகள்'], te: ['చూడండి', 'ఇవి కూడా చూడండి', 'చిహ్నాలు'], kn: ['ನೋಡಿ', 'ಇದನ್ನೂ ನೋಡಿ', 'ಚಿಹ್ನೆಗಳು'], ml: ['കാണുക', 'ഇതും കാണുക', 'ചിഹ്നങ്ങൾ'],
}).map(([k, [see, seeAlso, symbols]]) => [k, { see, seeAlso, symbols }]));

/** The title of a bibliography. */
export const INDIC_BIBLIOGRAPHY_TITLES: Readonly<Record<string, string>> = {
  hi: 'संदर्भ ग्रंथ सूची', bn: 'গ্রন্থপঞ্জি', pa: 'ਪੁਸਤਕ ਸੂਚੀ', gu: 'સંદર્ભ ગ્રંથસૂચિ',
  ta: 'நூற்பட்டியல்', te: 'గ్రంథసూచి', kn: 'ಗ್ರಂಥಸೂಚಿ', ml: 'ഗ്രന്ഥസൂചി',
};
