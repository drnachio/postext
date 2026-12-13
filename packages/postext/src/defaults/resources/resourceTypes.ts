import type { CaptionStyleConfig, PostextConfig, ResourceType } from '../../types.js';
import { cyrillicLanguageOf, presentTag, stringsFor } from '../../hyphenation/locale.js';
import { LATIN_RESOURCE_TYPE_STRINGS } from '../text/latinLanguageStrings.js';
import { INDIC_RESOURCE_TYPE_STRINGS } from '../text/indicLanguageStrings.js';
import { SEA_RESOURCE_TYPE_STRINGS } from '../text/seaLanguageStrings.js';
import { documentNumberedTypes, numbersThroughDocument } from './numberingScope.js';

/** Localised display strings for a built-in resource type. The numbering
 *  behaviour (template, reset, counter format) is language-independent and
 *  lives in {@link defaultResourceTypes}. */
interface ResourceTypeStrings {
  name: string;
  namePlural: string;
  shortLabel: string;
  captionPrefix: string;
}

/** Per-language strings for the three built-in types, one per bundled
 *  hyphenation language plus Chinese in each script, Japanese and Arabic
 *  (keyed by `stringsKeyOf`). English is the fallback for any locale not
 *  listed here. Add a language by adding a key. A language may also number
 *  its figures its own way (`numberingTemplate`, the house style being
 *  `{h1}.{n}`). */
const BUILTIN_TYPE_STRINGS: Record<string, { figure: ResourceTypeStrings; table: ResourceTypeStrings; video: ResourceTypeStrings; example: ResourceTypeStrings; numberingTemplate?: string }> = {
  en: {
    figure: { name: 'Figure', namePlural: 'Figures', shortLabel: 'Fig.', captionPrefix: 'Figure' },
    table: { name: 'Table', namePlural: 'Tables', shortLabel: 'Tab.', captionPrefix: 'Table' },
    video: { name: 'Video', namePlural: 'Videos', shortLabel: 'Video', captionPrefix: 'Video' },
    example: { name: 'Example', namePlural: 'Examples', shortLabel: 'Ex.', captionPrefix: 'Example' },
  },
  es: {
    figure: { name: 'Figura', namePlural: 'Figuras', shortLabel: 'Fig.', captionPrefix: 'Figura' },
    table: { name: 'Tabla', namePlural: 'Tablas', shortLabel: 'Tabla', captionPrefix: 'Tabla' },
    video: { name: 'Vídeo', namePlural: 'Vídeos', shortLabel: 'Vídeo', captionPrefix: 'Vídeo' },
    example: { name: 'Ejemplo', namePlural: 'Ejemplos', shortLabel: 'Ej.', captionPrefix: 'Ejemplo' },
  },
  fr: {
    figure: { name: 'Figure', namePlural: 'Figures', shortLabel: 'Fig.', captionPrefix: 'Figure' },
    table: { name: 'Tableau', namePlural: 'Tableaux', shortLabel: 'Tabl.', captionPrefix: 'Tableau' },
    video: { name: 'Vidéo', namePlural: 'Vidéos', shortLabel: 'Vidéo', captionPrefix: 'Vidéo' },
    example: { name: 'Exemple', namePlural: 'Exemples', shortLabel: 'Ex.', captionPrefix: 'Exemple' },
  },
  de: {
    figure: { name: 'Abbildung', namePlural: 'Abbildungen', shortLabel: 'Abb.', captionPrefix: 'Abbildung' },
    table: { name: 'Tabelle', namePlural: 'Tabellen', shortLabel: 'Tab.', captionPrefix: 'Tabelle' },
    video: { name: 'Video', namePlural: 'Videos', shortLabel: 'Video', captionPrefix: 'Video' },
    example: { name: 'Notenbeispiel', namePlural: 'Notenbeispiele', shortLabel: 'Nb.', captionPrefix: 'Notenbeispiel' },
  },
  it: {
    figure: { name: 'Figura', namePlural: 'Figure', shortLabel: 'Fig.', captionPrefix: 'Figura' },
    table: { name: 'Tabella', namePlural: 'Tabelle', shortLabel: 'Tab.', captionPrefix: 'Tabella' },
    video: { name: 'Video', namePlural: 'Video', shortLabel: 'Video', captionPrefix: 'Video' },
    example: { name: 'Esempio', namePlural: 'Esempi', shortLabel: 'Es.', captionPrefix: 'Esempio' },
  },
  el: {
    figure: { name: 'Εικόνα', namePlural: 'Εικόνες', shortLabel: 'Εικ.', captionPrefix: 'Εικόνα' },
    table: { name: 'Πίνακας', namePlural: 'Πίνακες', shortLabel: 'Πίν.', captionPrefix: 'Πίνακας' },
    video: { name: 'Βίντεο', namePlural: 'Βίντεο', shortLabel: 'Βίντεο', captionPrefix: 'Βίντεο' },
    example: { name: 'Παράδειγμα', namePlural: 'Παραδείγματα', shortLabel: 'Παρ.', captionPrefix: 'Παράδειγμα' },
  },
  ru: {
    figure: { name: 'Рисунок', namePlural: 'Рисунки', shortLabel: 'рис.', captionPrefix: 'Рис.' },
    table: { name: 'Таблица', namePlural: 'Таблицы', shortLabel: 'табл.', captionPrefix: 'Таблица' },
    video: { name: 'Видео', namePlural: 'Видео', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Пример', namePlural: 'Примеры', shortLabel: 'пример', captionPrefix: 'Пример' },
  },
  uk: {
    figure: { name: 'Рисунок', namePlural: 'Рисунки', shortLabel: 'рис.', captionPrefix: 'Рис.' },
    table: { name: 'Таблиця', namePlural: 'Таблиці', shortLabel: 'табл.', captionPrefix: 'Таблиця' },
    video: { name: 'Відео', namePlural: 'Відео', shortLabel: 'відео', captionPrefix: 'Відео' },
    example: { name: 'Приклад', namePlural: 'Приклади', shortLabel: 'приклад', captionPrefix: 'Приклад' },
  },
  be: {
    figure: { name: 'Малюнак', namePlural: 'Малюнкі', shortLabel: 'мал.', captionPrefix: 'Мал.' },
    table: { name: 'Табліца', namePlural: 'Табліцы', shortLabel: 'табл.', captionPrefix: 'Табліца' },
    video: { name: 'Відэа', namePlural: 'Відэа', shortLabel: 'відэа', captionPrefix: 'Відэа' },
    example: { name: 'Прыклад', namePlural: 'Прыклады', shortLabel: 'прыклад', captionPrefix: 'Прыклад' },
  },
  bg: {
    figure: { name: 'Фигура', namePlural: 'Фигури', shortLabel: 'фиг.', captionPrefix: 'Фиг.' },
    table: { name: 'Таблица', namePlural: 'Таблици', shortLabel: 'табл.', captionPrefix: 'Таблица' },
    video: { name: 'Видео', namePlural: 'Видеа', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Пример', namePlural: 'Примери', shortLabel: 'пример', captionPrefix: 'Пример' },
  },
  sr: {
    figure: { name: 'Слика', namePlural: 'Слике', shortLabel: 'сл.', captionPrefix: 'Слика' },
    table: { name: 'Табела', namePlural: 'Табеле', shortLabel: 'таб.', captionPrefix: 'Табела' },
    video: { name: 'Видео', namePlural: 'Видео', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Пример', namePlural: 'Примери', shortLabel: 'прим.', captionPrefix: 'Пример' },
  },
  mk: {
    figure: { name: 'Слика', namePlural: 'Слики', shortLabel: 'сл.', captionPrefix: 'Слика' },
    table: { name: 'Табела', namePlural: 'Табели', shortLabel: 'таб.', captionPrefix: 'Табела' },
    video: { name: 'Видео', namePlural: 'Видеа', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Пример', namePlural: 'Примери', shortLabel: 'пример', captionPrefix: 'Пример' },
  },
  kk: {
    figure: { name: 'Сурет', namePlural: 'Суреттер', shortLabel: 'сурет', captionPrefix: 'Сурет' },
    table: { name: 'Кесте', namePlural: 'Кестелер', shortLabel: 'кесте', captionPrefix: 'Кесте' },
    video: { name: 'Бейне', namePlural: 'Бейнелер', shortLabel: 'бейне', captionPrefix: 'Бейне' },
    example: { name: 'Мысал', namePlural: 'Мысалдар', shortLabel: 'мысал', captionPrefix: 'Мысал' },
  },
  ky: {
    figure: { name: 'Сүрөт', namePlural: 'Сүрөттөр', shortLabel: 'сүрөт', captionPrefix: 'Сүрөт' },
    table: { name: 'Таблица', namePlural: 'Таблицалар', shortLabel: 'табл.', captionPrefix: 'Таблица' },
    video: { name: 'Видео', namePlural: 'Видеолор', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Мисал', namePlural: 'Мисалдар', shortLabel: 'мисал', captionPrefix: 'Мисал' },
  },
  tt: {
    figure: { name: 'Рәсем', namePlural: 'Рәсемнәр', shortLabel: 'рәс.', captionPrefix: 'Рәсем' },
    table: { name: 'Таблица', namePlural: 'Таблицалар', shortLabel: 'табл.', captionPrefix: 'Таблица' },
    video: { name: 'Видео', namePlural: 'Видеолар', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Мисал', namePlural: 'Мисаллар', shortLabel: 'мисал', captionPrefix: 'Мисал' },
  },
  ba: {
    figure: { name: 'Һүрәт', namePlural: 'Һүрәттәр', shortLabel: 'һүр.', captionPrefix: 'Һүрәт' },
    table: { name: 'Таблица', namePlural: 'Таблицалар', shortLabel: 'табл.', captionPrefix: 'Таблица' },
    video: { name: 'Видео', namePlural: 'Видеолар', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Миҫал', namePlural: 'Миҫалдар', shortLabel: 'миҫал', captionPrefix: 'Миҫал' },
  },
  tg: {
    figure: { name: 'Расм', namePlural: 'Расмҳо', shortLabel: 'расм', captionPrefix: 'Расм' },
    table: { name: 'Ҷадвал', namePlural: 'Ҷадвалҳо', shortLabel: 'ҷадв.', captionPrefix: 'Ҷадвал' },
    video: { name: 'Видео', namePlural: 'Видеоҳо', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Мисол', namePlural: 'Мисолҳо', shortLabel: 'мисол', captionPrefix: 'Мисол' },
  },
  mn: {
    figure: { name: 'Зураг', namePlural: 'Зургууд', shortLabel: 'зураг', captionPrefix: 'Зураг' },
    table: { name: 'Хүснэгт', namePlural: 'Хүснэгтүүд', shortLabel: 'хүснэгт', captionPrefix: 'Хүснэгт' },
    video: { name: 'Видео', namePlural: 'Видеонууд', shortLabel: 'видео', captionPrefix: 'Видео' },
    example: { name: 'Жишээ', namePlural: 'Жишээнүүд', shortLabel: 'жишээ', captionPrefix: 'Жишээ' },
  },
  pt: {
    figure: { name: 'Figura', namePlural: 'Figuras', shortLabel: 'Fig.', captionPrefix: 'Figura' },
    table: { name: 'Tabela', namePlural: 'Tabelas', shortLabel: 'Tab.', captionPrefix: 'Tabela' },
    video: { name: 'Vídeo', namePlural: 'Vídeos', shortLabel: 'Vídeo', captionPrefix: 'Vídeo' },
    example: { name: 'Exemplo', namePlural: 'Exemplos', shortLabel: 'Ex.', captionPrefix: 'Exemplo' },
  },
  ca: {
    figure: { name: 'Figura', namePlural: 'Figures', shortLabel: 'Fig.', captionPrefix: 'Figura' },
    table: { name: 'Taula', namePlural: 'Taules', shortLabel: 'Taula', captionPrefix: 'Taula' },
    video: { name: 'Vídeo', namePlural: 'Vídeos', shortLabel: 'Vídeo', captionPrefix: 'Vídeo' },
    example: { name: 'Exemple', namePlural: 'Exemples', shortLabel: 'Ex.', captionPrefix: 'Exemple' },
  },
  nl: {
    figure: { name: 'Figuur', namePlural: 'Figuren', shortLabel: 'Fig.', captionPrefix: 'Figuur' },
    table: { name: 'Tabel', namePlural: 'Tabellen', shortLabel: 'Tab.', captionPrefix: 'Tabel' },
    video: { name: 'Video', namePlural: "Video's", shortLabel: 'Video', captionPrefix: 'Video' },
    example: { name: 'Voorbeeld', namePlural: 'Voorbeelden', shortLabel: 'Vb.', captionPrefix: 'Voorbeeld' },
  },
  // Chinese numbers figures by chapter with a hyphen: 图1-1, 表2-3.
  'zh-hans': {
    figure: { name: '图', namePlural: '图', shortLabel: '图', captionPrefix: '图' },
    table: { name: '表', namePlural: '表', shortLabel: '表', captionPrefix: '表' },
    video: { name: '视频', namePlural: '视频', shortLabel: '视频', captionPrefix: '视频' },
    example: { name: '谱例', namePlural: '谱例', shortLabel: '谱例', captionPrefix: '谱例' },
    numberingTemplate: '{h1}-{n}',
  },
  'zh-hant': {
    figure: { name: '圖', namePlural: '圖', shortLabel: '圖', captionPrefix: '圖' },
    table: { name: '表', namePlural: '表', shortLabel: '表', captionPrefix: '表' },
    video: { name: '影片', namePlural: '影片', shortLabel: '影片', captionPrefix: '影片' },
    example: { name: '譜例', namePlural: '譜例', shortLabel: '譜例', captionPrefix: '譜例' },
    numberingTemplate: '{h1}-{n}',
  },
  // Japanese books name them 図 and 表 and number them by chapter with a
  // hyphen too (図1-1, 表2-3; JLReq §4.3, ja-typography §12): a vertical
  // book's horizontal captions read the same.
  ja: {
    figure: { name: '図', namePlural: '図', shortLabel: '図', captionPrefix: '図' },
    table: { name: '表', namePlural: '表', shortLabel: '表', captionPrefix: '表' },
    video: { name: '動画', namePlural: '動画', shortLabel: '動画', captionPrefix: '動画' },
    example: { name: '譜例', namePlural: '譜例', shortLabel: '譜例', captionPrefix: '譜例' },
    numberingTemplate: '{h1}-{n}',
  },
  // Korean books name them 그림 and 표 and number them by chapter with a
  // hyphen (그림 1-1, 표 2-3), as Chinese and Japanese books do (#2013).
  ko: {
    figure: { name: '그림', namePlural: '그림', shortLabel: '그림', captionPrefix: '그림' },
    table: { name: '표', namePlural: '표', shortLabel: '표', captionPrefix: '표' },
    video: { name: '동영상', namePlural: '동영상', shortLabel: '동영상', captionPrefix: '동영상' },
    example: { name: '악보 예', namePlural: '악보 예', shortLabel: '악보 예', captionPrefix: '악보 예' },
    numberingTemplate: '{h1}-{n}',
  },
  // Arabic numbers by chapter with a hyphen too (شكل ٢-٣, «الجدول ١-٢»):
  // a full stop between two Arabic-Indic digits reads as the decimal
  // separator ٫ at a glance.
  ar: {
    figure: { name: 'شكل', namePlural: 'أشكال', shortLabel: 'شكل', captionPrefix: 'شكل' },
    table: { name: 'جدول', namePlural: 'جداول', shortLabel: 'جدول', captionPrefix: 'جدول' },
    video: { name: 'فيديو', namePlural: 'مقاطع الفيديو', shortLabel: 'فيديو', captionPrefix: 'فيديو' },
    example: { name: 'مثال', namePlural: 'أمثلة', shortLabel: 'مثال', captionPrefix: 'مثال' },
    numberingTemplate: '{h1}-{n}',
  },
  ...LATIN_RESOURCE_TYPE_STRINGS,
  ...INDIC_RESOURCE_TYPE_STRINGS,
  ...SEA_RESOURCE_TYPE_STRINGS,
};

/** Resolve a (possibly regional) locale tag like `es-ES` or `pt_BR` to a
 *  strings entry, falling back to English. */
function stringsForLocale(locale: string): { figure: ResourceTypeStrings; table: ResourceTypeStrings; video: ResourceTypeStrings; example: ResourceTypeStrings; numberingTemplate?: string } {
  return stringsFor(BUILTIN_TYPE_STRINGS, locale);
}

/** The document language the built-in strings follow: `config.locale`, else
 *  the hyphenation locale, else English — the resolution the table
 *  continuation strings use too. A blank tag counts as unset. */
export function documentLocale(config: PostextConfig | undefined): string {
  return presentTag(config?.locale) ?? presentTag(config?.bodyText?.hyphenation?.locale) ?? 'en';
}

/** Cyrillic languages whose tables carry their captions as in most Latin
 *  books, on one line. */
const INLINE_TABLE_CAPTIONS: ReadonlySet<string> = new Set(['mk', 'sr']);

/** The caption of a table in the Russian tradition (#1747), Bulgarian
 *  included: over the table, «Таблица 1» on a line of its own set right and
 *  the title centred under it. */
function defaultTableCaption(locale: string): CaptionStyleConfig | undefined {
  const language = cyrillicLanguageOf(locale);
  if (language === undefined || INLINE_TABLE_CAPTIONS.has(language)) return undefined;
  return { position: 'above', labelLine: 'own', labelAlign: 'right', align: 'center' };
}

/** Built-in resource types provided when a config does not define its own,
 *  localised to `locale` (defaults to English): figures, tables and videos
 *  (#454), each numbered on its own. All reset their counter on
 *  every `h1` and number as `{h1}.{n}` (e.g. "Figure 2.3"), or `{h1}-{n}` in
 *  Chinese ("图 2-3"), Japanese ("図 2-3") and Arabic ("شكل 2-3"), using
 *  decimal counters. New objects are returned on every call so callers may
 *  freely mutate the result. */
export function defaultResourceTypes(locale = 'en'): ResourceType[] {
  const s = stringsForLocale(locale);
  const numberingTemplate = s.numberingTemplate ?? '{h1}.{n}';
  const tableCaption = defaultTableCaption(locale);
  return [
    {
      id: 'figure',
      ...s.figure,
      numberingTemplate,
      resetOn: 'h1',
      counterFormat: 'decimal',
    },
    {
      id: 'table',
      ...s.table,
      numberingTemplate,
      resetOn: 'h1',
      counterFormat: 'decimal',
      ...(tableCaption ? { captionStyle: tableCaption } : {}),
    },
    defaultVideoResourceType(locale),
  ];
}

/** The built-in `video` type (#454) in `locale`: numbered like figures and
 *  tables, in a sequence of its own (Video 1.1, Vídeo 1.1, 视频1-1). */
export function defaultVideoResourceType(locale = 'en'): ResourceType {
  const s = stringsForLocale(locale);
  return {
    id: 'video',
    ...s.video,
    numberingTemplate: s.numberingTemplate ?? '{h1}.{n}',
    resetOn: 'h1',
    counterFormat: 'decimal',
  };
}

/** The built-in `example` type (#1172) in `locale`: music examples, numbered
 *  like figures in a sequence of their own (Example 2.1, Ejemplo 2.1,
 *  Notenbeispiel 2.1, 谱例2-1). Not among {@link defaultResourceTypes}:
 *  a book gets it when it has a resource typed `example`. */
export function defaultExampleResourceType(locale = 'en'): ResourceType {
  const s = stringsForLocale(locale);
  return {
    id: 'example',
    ...s.example,
    numberingTemplate: s.numberingTemplate ?? '{h1}.{n}',
    resetOn: 'h1',
    counterFormat: 'decimal',
  };
}

/** The id of the built-in type of the tables and pictures GitHub-flavoured
 *  Markdown writes with no caption (#1950): set where they stand, with no
 *  label, number nor caption. */
export const UNNUMBERED_RESOURCE_TYPE_ID = 'unnumbered';

/** The built-in `unnumbered` type (see {@link UNNUMBERED_RESOURCE_TYPE_ID}). */
export function unnumberedResourceType(): ResourceType {
  return {
    id: UNNUMBERED_RESOURCE_TYPE_ID,
    name: 'Unnumbered',
    namePlural: 'Unnumbered',
    shortLabel: '',
    captionPrefix: '',
    numberingTemplate: '',
    resetOn: 'never',
    counterFormat: 'decimal',
    defaultPlacement: { position: 'here' },
  };
}

/** The resource types a build numbers with: the document's
 *  `resourceTypes`, else the built-in ones, counted through the document
 *  under `numbering.scope: 'document'` (see `numberingConfigOf`). A list saved before videos
 *  existed (#454) has no `video` type: the built-in one is added when a
 *  video resource is typed `video`, so such a book numbers its videos
 *  without editing its types. */
export function effectiveResourceTypes(
  config: PostextConfig | undefined,
  resources: ReadonlyArray<{ typeId: string }> = [],
): ResourceType[] {
  const locale = documentLocale(config);
  const types = config?.resourceTypes ? completeResourceTypes(config.resourceTypes, locale) : defaultResourceTypes(locale);
  const extra: ResourceType[] = [];
  if (!types.some((t) => t.id === 'video') && resources.some((r) => r.typeId === 'video')) extra.push(defaultVideoResourceType(locale));
  // Music examples (#1172) likewise, in any list that lacks the type.
  if (!types.some((t) => t.id === 'example') && resources.some((r) => r.typeId === 'example')) extra.push(defaultExampleResourceType(locale));
  // The tables and pictures of GitHub-flavoured Markdown with no caption
  // (#1950), likewise.
  if (!types.some((t) => t.id === UNNUMBERED_RESOURCE_TYPE_ID) && resources.some((r) => r.typeId === UNNUMBERED_RESOURCE_TYPE_ID)) extra.push(unnumberedResourceType());
  const all = extra.length > 0 ? [...types, ...extra] : types;
  // An article counts them through the document (#2007).
  return numbersThroughDocument(config) ? documentNumberedTypes(all) : all;
}

const RESET_LEVELS: readonly string[] = ['never', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6'];

/** Whether `value` is a `resetOn` the numbering knows. */
export function isResourceCounterReset(value: unknown): value is ResourceType['resetOn'] {
  return typeof value === 'string' && RESET_LEVELS.includes(value);
}

/** A resource type a config wrote in part (#916) with the fields it left out
 *  filled in: the built-in type of the same id gives them (`figure`,
 *  `table`, `video` in the document's language), else the built-in
 *  numbering (`{h1}.{n}`, reset on every `h1`, decimal) and the type's own
 *  name for the labels (`name` falls back to the id). The short label
 *  follows a `name` the type gives before the built-in one. A `resetOn` that names
 *  no level becomes `h1` too (`collectConfigWarnings` reports it). */
export function completeResourceType(type: Partial<ResourceType> & { id: string }, locale = 'en'): ResourceType {
  const builtIn = [...defaultResourceTypes(locale), defaultExampleResourceType(locale)].find((t) => t.id === type.id);
  const str = (v: unknown): v is string => typeof v === 'string';
  const name = str(type.name) ? type.name : builtIn?.name ?? String(type.id);
  return {
    ...builtIn,
    ...type,
    name,
    // A type that names itself is cited by that name, as references read a
    // type with no `shortLabel` before #916 (#1037): `{ id: 'table', name:
    // 'Table' }` reads «Table 1», not the built-in «Tab. 1».
    shortLabel: str(type.shortLabel) ? type.shortLabel : str(type.name) ? type.name : builtIn?.shortLabel ?? name,
    captionPrefix: str(type.captionPrefix) ? type.captionPrefix : builtIn?.captionPrefix ?? name,
    numberingTemplate: str(type.numberingTemplate) ? type.numberingTemplate : builtIn?.numberingTemplate ?? stringsForLocale(locale).numberingTemplate ?? '{h1}.{n}',
    resetOn: isResourceCounterReset(type.resetOn) ? type.resetOn : builtIn?.resetOn ?? 'h1',
    counterFormat: str(type.counterFormat) ? type.counterFormat : 'decimal',
  } as ResourceType;
}

/** A config's resource types, each one whole (see {@link completeResourceType}).
 *  The same array comes back when none lacks a field, so the memos keyed by
 *  it keep hitting. */
export function completeResourceTypes(types: readonly ResourceType[], locale = 'en'): ResourceType[] {
  const whole = (t: ResourceType): boolean =>
    typeof t.name === 'string' && typeof t.shortLabel === 'string' && typeof t.captionPrefix === 'string' &&
    typeof t.numberingTemplate === 'string' && isResourceCounterReset(t.resetOn) && typeof t.counterFormat === 'string';
  if (!Array.isArray(types)) return defaultResourceTypes(locale);
  if (types.every((t) => t && whole(t))) return types as ResourceType[];
  return types.filter((t) => t && typeof t === 'object').map((t) => (whole(t) ? t : completeResourceType(t, locale)));
}
