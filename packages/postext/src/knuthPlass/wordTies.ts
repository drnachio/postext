import { WORDS_AND_SPACES_RE, isBreakingSpace } from '../measure/spaces.js';
import { cyrillicLanguageOf, languageOf } from '../hyphenation/locale.js';

/**
 * Words kept together by the custom of a language (#1747,
 * `bodyText.wordTies`): the spaces of a text a line should not break at,
 * as Russian, Ukrainian, Belarusian, Bulgarian, Serbian and Macedonian
 * editors mark them (Milchin & Cheltsova, *Spravochnaya kniga redaktora i
 * korrektora*), and what of it holds for the other languages written in
 * Cyrillic; and the one-letter words Polish, Czech, Slovak, Slovenian and
 * Croatian editors keep off a line's end, and the Hungarian articles
 * (#1965: Polish *zawieszki*, Czech and Slovak *neslabičné předložky*, the
 * `\nobreakspace` of LaTeX's `polski` and `csquotes` users).
 *
 * - Soft ties: a short preposition, conjunction or particle with the next
 *   word («в лесу», «и он»), an enclitic particle with the one before
 *   («сказал бы», «он же»).
 * - Strict ties: initials with the surname («А. С. Пушкин»), a number with
 *   its unit or sign («5 кг», «№ 7», «§ 3», «1812 г.», «XIX в.»), the parts
 *   of an abbreviation («и т. д.», «н. э.»), an abbreviation with what it
 *   names («рис. 5», «им. Чехова»), the groups of a large number
 *   («1 000 000»), the space before a dash, which starts no line, and a
 *   word of one or two letters that opens a sentence («В лесу»).
 */
export interface WordTie {
  /** Offset of the space. */
  at: number;
  strict: boolean;
  /** The words the space joins, as printed. */
  text: string;
}

interface TieWords {
  /** Words that end no line. */
  next: string;
  /** Words that start no line. */
  prev?: string;
  /** Abbreviations (without the stop) kept with the number or name they
   *  announce. */
  before?: string;
  /** Units and abbreviations kept with the number before them. */
  after?: string;
}

/** The SI units and signs as Latin-script languages write them. */
const LATIN_UNITS = 'g dag kg mg t m cm mm km µm nm l ml dl ha s min h Hz kHz MHz V kV W kW J kJ Pa kPa K A N mol MB GB kB % ‰ °C';

const UNITS = 'г кг мг т ц м см мм км мкм нм л мл га с мин ч сут Гц кГц МГц В кВ Вт кВт Дж кДж Па кПа К А Н моль Мб Гб кб % ‰ °C °С';

const WORDS: Readonly<Record<string, TieWords>> = {
  ru: {
    next: 'а в во да до за и из к ко на не ни но о об обо от по под при про с со у без для над или как что',
    prev: 'же ж бы б ли ль',
    before: 'с стр гл рис табл т тт ч п пп ст разд вып кн им ул д корп кв г гг акад проф св см ср черт илл прил',
    after: `${UNITS} г гг в вв руб коп тыс млн млрд экз стр чел лет`,
  },
  uk: {
    next: 'а або в від до з за зі із і й та на над не ні о об по під при про у для без що як',
    prev: 'же ж би б',
    before: 'с гл рис табл т ч п ст розд вип кн ім вул буд р рр акад проф див пор',
    after: `${UNITS} р рр ст грн коп тис млн млрд прим стор осіб`,
  },
  be: {
    next: 'а ад аб без для да за з са са і й ў у к на над не ні па пад пры пра або што як',
    prev: 'жа ж бы б',
    before: 'с гл мал табл т ч п арт разд вып кн імя вул д г гг акад праф гл',
    after: `${UNITS} г гг ст стст руб кап тыс млн млрд экз`,
  },
  bg: {
    next: 'а във в до за и из към на над не ни но о от по под при с със у без или да',
    prev: 'ли',
    before: 'с стр гл фиг табл т ч чл ал вж ср ул бул д-р проф акад св',
    after: `${UNITS} г в лв ст хил млн млрд бр`,
  },
  sr: {
    next: 'а без да до за и из к ка код на над не ни но о од по под при с са у или што',
    prev: 'ли',
    before: 'стр гл сл таб т чл бр ул др проф акад св вид',
    after: `${UNITS} г в дин хиљ мил бр`,
  },
  mk: {
    next: 'а без во в да до за и из кај кон на над не ни но о од по под при с со у или што',
    prev: 'ли',
    before: 'стр гл сл таб т чл бр ул д-р проф акад св вид',
    after: `${UNITS} г в ден мил бр`,
  },
  tg: { next: 'аз ба бе бо дар то ва ё', before: 'с саҳ ҷ', after: UNITS },
  pl: { next: 'a i o u w z', before: 's str rys tab nr t ust pkt art', after: `${LATIN_UNITS} zł gr tys mln mld r w` },
  cs: { next: 'k s v z o u a i', before: 's str obr tab č odst písm', after: `${LATIN_UNITS} Kč h tis mil mld` },
  sk: { next: 'k s v z o u a i', before: 's str obr tab č ods písm', after: `${LATIN_UNITS} € tis mil mld` },
  sl: { next: 'k s v z o u a i', before: 'str sl tab št čl', after: `${LATIN_UNITS} € tis mio mrd` },
  hr: { next: 'a i o u s k z', before: 'str sl tab br čl', after: `${LATIN_UNITS} kn € tis mil mlrd` },
  hu: { next: 'a az', after: `${LATIN_UNITS} Ft ezer millió milliárd` },
};

/** The languages written in Latin letters that tie words (#1965). */
const LATIN_TIES: ReadonlySet<string> = new Set(['pl', 'cs', 'sk', 'sl', 'hr', 'hu']);

/** The language whose words `bodyText.wordTies` ties in a text in `tag`:
 *  a language written in Cyrillic (#1747), or Polish, Czech, Slovak,
 *  Slovenian, Croatian or Hungarian (#1965); `undefined` for any other,
 *  whose text ties nothing. */
export function wordTieLanguageOf(tag: unknown): string | undefined {
  const cyrillic = cyrillicLanguageOf(tag);
  if (cyrillic !== undefined) return cyrillic;
  const language = languageOf(tag);
  return LATIN_TIES.has(language) ? language : undefined;
}

/** Languages with no list of their own: their particles follow the word
 *  they govern, so only the strict ties hold. */
const PLAIN: TieWords = { next: '', before: 'с стр', after: UNITS };

const set = (s: string | undefined): ReadonlySet<string> => new Set((s ?? '').split(' ').filter(Boolean));

interface TieRules {
  next: ReadonlySet<string>;
  prev: ReadonlySet<string>;
  before: ReadonlySet<string>;
  after: ReadonlySet<string>;
}

const compiled = new Map<string, TieRules>();

function rulesOf(language: string): TieRules {
  let rules = compiled.get(language);
  if (!rules) {
    const words = WORDS[language] ?? PLAIN;
    rules = { next: set(words.next), prev: set(words.prev), before: set(words.before), after: set(words.after) };
    compiled.set(language, rules);
  }
  return rules;
}

const OPENING = /^[\s«„“"'(\[—–-]+/u;
const CLOSING = '»”“"\')].,;:!?…';
const INITIAL = /^\p{Lu}\.(?:-?\p{Lu}\.)*$/u;
const SURNAME = /^\p{Lu}\p{L}+/u;
const DIGITS = /^\d+(?:[.,–—-]\d+)*$/;
const ROMAN = /^[IVXLCDMІХ]+(?:[–—-][IVXLCDMІХ]+)?$/;
const OPENS_SENTENCE = /^\p{Lu}\p{Ll}?$/u;
const SENTENCE_END = /[.!?…]$/u;
const ABBREVIATED = /^\p{Ll}{1,4}\.$/u;

/** `s` without the characters of `chars` it ends in. A loop and not a
 *  `[…]+$`, whose time grows with the square of a run inside the word. */
function dropEnd(s: string, chars: string): string {
  let end = s.length;
  while (end > 0 && chars.includes(s[end - 1]!)) end--;
  return s.slice(0, end);
}

/** `s` with its closing characters, if any, as one stop. */
function dotted(s: string): string {
  const bare = dropEnd(s, CLOSING);
  return bare === s ? s : `${bare}.`;
}

/** The ties of `text` in `language` (an ISO 639 code), in order of offset. */
export function wordTies(text: string, language: string): WordTie[] {
  const out: WordTie[] = [];
  const rules = rulesOf(language);
  // The words between ordinary spaces; a no-break space is in the word.
  const words: { start: number; text: string }[] = [];
  for (const m of text.matchAll(WORDS_AND_SPACES_RE)) if (!isBreakingSpace(m[0][0])) words.push({ start: m.index, text: m[0] });
  for (let i = 0; i + 1 < words.length; i++) {
    const a = words[i]!;
    const b = words[i + 1]!;
    const at = a.start + a.text.length;
    if (b.start !== at + 1 || text[at] !== ' ') continue;
    const tie = tieBetween(a.text, b.text, words[i + 2]?.text, words[i - 1]?.text, rules);
    if (tie) out.push({ at, strict: tie === 'strict', text: `${a.text} ${b.text}` });
  }
  return out;
}

function tieBetween(a: string, b: string, next: string | undefined, prev: string | undefined, rules: TieRules): 'strict' | 'soft' | undefined {
  // A dash set off by spaces starts no line.
  if (b === '—' || b === '–') return 'strict';
  const left = a.replace(OPENING, '');
  const right = dropEnd(b, CLOSING);
  // № 7, § 3.
  if (/^(?:№№?|§§?)$/u.test(left)) return 'strict';
  // Initials and the surname, on either side.
  if (INITIAL.test(left) && (INITIAL.test(b) || SURNAME.test(b))) return 'strict';
  if (INITIAL.test(dropEnd(b, '»”“",;:)]')) && SURNAME.test(left) && /\p{L}$/u.test(a) && (next === undefined || INITIAL.test(dotted(next)) || INITIAL.test(b.replace(/[,;:)]$/u, '')))) {
    // «Пушкин А. С.», not «… Москва А. потом»: a word that opens with a
    // capital before an initial that ends the clause or goes on in another.
    if (next === undefined || /[,;:)]$/u.test(b) || INITIAL.test(dropEnd(next, ',;:)»'))) return 'strict';
  }
  const number = DIGITS.test(left) || ROMAN.test(left);
  if (number) {
    const unit = right.replace(/\.$/u, '');
    if (rules.after.has(unit) || rules.after.has(unit.toLowerCase())) return 'strict';
    // 1 000 000.
    if (/^\d{1,3}$/.test(left) && /^\d{3}$/.test(right)) return 'strict';
  }
  // т. д., т. е., н. э.: two abbreviations in a row, and «и т. д.».
  if (ABBREVIATED.test(left) && ABBREVIATED.test(dropEnd(b, '»”“",;:)]'))) return 'strict';
  // рис. 5, с. 14–17, им. Чехова; not the year of «1812 г. Наполеон».
  if (left.endsWith('.') && rules.before.has(left.slice(0, -1).toLowerCase()) && !(prev !== undefined && (DIGITS.test(prev.replace(OPENING, '')) || ROMAN.test(prev)))) {
    if (DIGITS.test(right) || ROMAN.test(right) || (/^(?:им|ім|ул|вул|г|акад|проф|праф|св|бул)$/u.test(left.slice(0, -1).toLowerCase()) && SURNAME.test(b))) return 'strict';
  }
  if (rules.prev.has(right.toLowerCase())) return 'soft';
  if (rules.next.has(left.toLowerCase())) return OPENS_SENTENCE.test(left) && (prev === undefined || SENTENCE_END.test(dropEnd(prev, '»”“")]'))) ? 'strict' : 'soft';
  return undefined;
}
