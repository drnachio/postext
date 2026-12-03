// What the editions of the guide say about the book and the Sandbox,
// held to the code that makes it true: each edition's body size and
// leading, the groups of the Design panel, the viewer's tabs, the regions
// whose punctuation keeps a full square, what the Chinese edition itself
// sets, what the Japanese edition says of its own design, and the length of
// a vertical book's lines in the HTML view.

import { describe, expect, it } from 'vitest';
import { buildDocument, resolveCjkConfig, type CjkRegion, type PostextConfig } from 'postext';
import { folioOfBook } from 'postext/production';
import { DEFAULT_MARKDOWN_AR, DEFAULT_MARKDOWN_CA, DEFAULT_MARKDOWN_EN, DEFAULT_MARKDOWN_ES, DEFAULT_MARKDOWN_JA, DEFAULT_MARKDOWN_PT_BR, DEFAULT_MARKDOWN_FR, DEFAULT_MARKDOWN_DE, DEFAULT_MARKDOWN_IT, DEFAULT_MARKDOWN_EL, DEFAULT_MARKDOWN_RU, DEFAULT_MARKDOWN_ZH_HANS } from './index.js';
import { createPostextGuideConfig } from '../context/guideConfig.js';
import { GUIDE_FOLIO } from '../context/guideKit.js';
import { SETTINGS_GROUPS, type SettingsGroupId } from '../sidebar/sections/registry.js';
import { DEFAULT_LABELS } from '../types/defaultLabels.js';
import { VIEWPORT_TABS } from '../storage/viewHash.js';
import { buildHtmlConfigOverride } from '../viewport/html/HtmlPreview/configOverride.js';

const spanish = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/es.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const catalan = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/ca.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const chinese = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/zh.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const arabic = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/ar.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const japanese = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/ja.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const portuguese = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/pt.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const french = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/fr.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const german = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/de.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const italian = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/it.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const greek = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/el.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const russian = (await import(/* @vite-ignore */ new URL('../../../../apps/web/messages/ru.json', import.meta.url).href)) as {
  default: { Sandbox: Record<string, string> };
};
const siteLocales = (await import(/* @vite-ignore */ new URL('../../../../apps/web/src/i18n/locales.ts', import.meta.url).href)) as {
  LOCALE_INFO: Record<string, unknown>;
};

type Edition = 'en' | 'es' | 'ca' | 'zh-Hans' | 'ar' | 'ja' | 'pt-BR' | 'fr' | 'de' | 'it' | 'el' | 'ru';
const EDITIONS: Record<Edition, string> = {
  en: DEFAULT_MARKDOWN_EN, es: DEFAULT_MARKDOWN_ES, ca: DEFAULT_MARKDOWN_CA, 'zh-Hans': DEFAULT_MARKDOWN_ZH_HANS, ar: DEFAULT_MARKDOWN_AR,
  ja: DEFAULT_MARKDOWN_JA, 'pt-BR': DEFAULT_MARKDOWN_PT_BR, fr: DEFAULT_MARKDOWN_FR, de: DEFAULT_MARKDOWN_DE, it: DEFAULT_MARKDOWN_IT, el: DEFAULT_MARKDOWN_EL, ru: DEFAULT_MARKDOWN_RU,
};

const KANJI_DIGITS = '〇一二三四五六七八九';
/** A number in kanji as the vertical Japanese edition writes it: counted
 *  (十六, 百七十) or positional (一七〇), with ・ for the decimal point
 *  (九・二五). */
function kanjiNumber(written: string): number {
  const [whole, fraction] = written.split('・');
  let n = 0;
  if (/[十百千]/.test(whole!)) {
    let digit = 0;
    for (const ch of whole!) {
      const d = KANJI_DIGITS.indexOf(ch);
      if (d >= 0) { digit = d; continue; }
      n += (digit || 1) * ({ 十: 10, 百: 100, 千: 1000 } as Record<string, number>)[ch]!;
      digit = 0;
    }
    n += digit;
  } else {
    for (const ch of whole!) n = n * 10 + KANJI_DIGITS.indexOf(ch);
  }
  return fraction ? Number(`${n}.${[...fraction].map((c) => KANJI_DIGITS.indexOf(c)).join('')}`) : n;
}

/** A number as an edition writes it — Arabic-Indic digits and the Arabic
 *  decimal separator ٫ in the Arabic one, a decimal comma in the Spanish,
 *  Catalan, Portuguese, French, German, Italian, Greek and Russian ones, kanji in the Japanese one — as a JavaScript number. */
const numberOf = (written: string | undefined): number =>
  /^[〇一二三四五六七八九十百千・]+$/.test(written ?? '')
    ? kanjiNumber(written!)
    : Number((written ?? '').replace(/[٠-٩]/g, (d) => String(d.charCodeAt(0) - 0x0660)).replace(/[,٫]/, '.'));
/** A number in any of those forms, for the regular expressions below. */
const N = '[\\d٠-٩]+(?:[.,٫][\\d٠-٩]+)?';

/** The first match of `re` in the edition, or a failure naming what is missing. */
function claim(edition: Edition, re: RegExp): RegExpMatchArray {
  const m = EDITIONS[edition].match(re);
  expect(m, `${edition}: ${re}`).not.toBeNull();
  return m!;
}

// Every glyph one em of the size in the font string: enough to see where
// the engine breaks a line of Chinese.
class StubContext {
  font = '16px serif';
  letterSpacing = '0px';
  measureText(text: string) {
    const em = parseFloat(this.font.split(/\s+/).find((t) => t.endsWith('px')) ?? '16');
    return { width: [...text].length * em, actualBoundingBoxAscent: em * 0.88, actualBoundingBoxDescent: em * 0.12, fontBoundingBoxAscent: em * 0.88, fontBoundingBoxDescent: em * 0.12 };
  }
}
(globalThis as unknown as { OffscreenCanvas: unknown }).OffscreenCanvas = class {
  getContext(): StubContext {
    return new StubContext();
  }
};

describe('what the guide says about itself and the Sandbox', () => {
  it('gives each edition’s own body size and leading', () => {
    const stated: Record<Edition, RegExp> = {
      en: /this book uses (\d+(?:\.\d+)?) points on (\d+(?:\.\d+)?)/,
      es: /este libro usa (\d+(?:,\d+)?) puntos sobre (\d+(?:,\d+)?)/,
      ca: /aquest llibre fa servir (\d+(?:,\d+)?) punts sobre (\d+(?:,\d+)?)/,
      'zh-Hans': /本书用(\d+(?:\.\d+)?) ?pt的字号配(\d+(?:\.\d+)?) ?pt的行距/,
      ar: new RegExp(`(?:يستخدم|يستعمل) هذا الكتاب (${N}) نقطة على (${N})`),
      ja: /本書は([〇一二三四五六七八九十・]+)ポイントの文字を([〇一二三四五六七八九十・]+)ポイントの行送りで組/,
      'pt-BR': /este livro usa (\d+(?:,\d+)?) pontos sobre (\d+(?:,\d+)?)/,
      fr: /ce livre utilise (\d+(?:,\d+)?) points sur (\d+(?:,\d+)?)/,
      de: /dieses Buch verwendet (\d+(?:,\d+)?) auf (\d+(?:,\d+)?) Punkt/,
      it: /questo libro usa (\d+(?:,\d+)?) punti su (\d+(?:,\d+)?)/,
      el: /αυτό το βιβλίο χρησιμοποιεί (\d+(?:,\d+)?) στιγμές σε (\d+(?:,\d+)?)/,
      ru: /эт(?:а|ой|у) книг[а-яё]*[^.\n]*?(\d+(?:,\d+)?)[^.\n\d]*?(\d+(?:,\d+)?)/,
    };
    for (const edition of Object.keys(stated) as Edition[]) {
      const [, size, leading] = claim(edition, stated[edition]);
      const body = createPostextGuideConfig(edition).bodyText!;
      expect(body.fontSize, edition).toEqual({ value: numberOf(size), unit: 'pt' });
      expect(body.lineHeight, edition).toEqual({ value: numberOf(leading), unit: 'pt' });
    }
  });

  it('names every group of the Design panel, in its order', () => {
    // The Chinese edition names the groups in Chinese; the Sandbox has no
    // Chinese labels to read them from.
    const zh: Record<SettingsGroupId, string> = {
      page: '页面与分栏', writing: '书写系统', colors: '颜色', text: '文字排版', composition: '排版规则', headings: '标题与目录', lists: '列表',
      figures: '图与表', callouts: '标注框', exercises: '练习', comics: '漫画', running: '页眉页脚', parts: '篇', output: '导出', folio: 'folio', cover: '封面', advanced: '高级',
    };
    expect(Object.keys(zh)).toEqual(SETTINGS_GROUPS.map((g) => g.id));
    const names: Record<Edition, string[]> = {
      en: SETTINGS_GROUPS.map((g) => (DEFAULT_LABELS[g.labelKey] as string).replace(/&/g, 'and').toLowerCase()),
      es: SETTINGS_GROUPS.map((g) => spanish.default.Sandbox[g.labelKey]!.toLowerCase()),
      ca: SETTINGS_GROUPS.map((g) => catalan.default.Sandbox[g.labelKey]!.toLowerCase()),
      'zh-Hans': SETTINGS_GROUPS.map((g) => zh[g.id]),
      ar: SETTINGS_GROUPS.map((g) => arabic.default.Sandbox[g.labelKey]!.toLowerCase()),
      ja: SETTINGS_GROUPS.map((g) => japanese.default.Sandbox[g.labelKey]!.toLowerCase()),
      'pt-BR': SETTINGS_GROUPS.map((g) => portuguese.default.Sandbox[g.labelKey]!.toLowerCase()),
      fr: SETTINGS_GROUPS.map((g) => french.default.Sandbox[g.labelKey]!.toLowerCase()),
      de: SETTINGS_GROUPS.map((g) => german.default.Sandbox[g.labelKey]!.replace(/&/g, 'und').toLowerCase()),
      it: SETTINGS_GROUPS.map((g) => italian.default.Sandbox[g.labelKey]!.toLowerCase()),
      el: SETTINGS_GROUPS.map((g) => greek.default.Sandbox[g.labelKey]!.toLowerCase()),
      ru: SETTINGS_GROUPS.map((g) => russian.default.Sandbox[g.labelKey]!.toLowerCase()),
    };
    const lists: Record<Edition, RegExp> = {
      en: /The \*\*Design\*\* panel edits[^:]*: ([^.]*)\./,
      es: /El panel \*\*Diseño\*\* edita[^:]*: ([^.]*)\./,
      ca: /El tauler \*\*Disseny\*\* edita[^:]*: ([^.]*)\./,
      'zh-Hans': /\*\*Design\*\*面板用来编辑[^：]*：([^。]*)。/,
      ar: /تحرّر لوحة \*\*التصميم\*\*[^:]*: ([^.]*)\./,
      ja: /\*\*デザイン\*\*パネルは[^：]*：([^。]*)。/,
      'pt-BR': /O painel \*\*Design\*\* edita[^:]*: ([^.]*)\./,
      fr: /Le panneau \*\*Maquette\*\* édite[^:]*: ([^.]*)\./,
      de: /Das Bedienfeld \*\*Gestaltung\*\* bearbeitet[^:]*: ([^.]*)\./,
      it: /Il pannello \*\*Grafica\*\* modifica[^:]*: ([^.]*)\./,
      el: /Το πάνελ \*\*Σχεδίαση\*\* επεξεργάζεται[^:]*: ([^.]*)\./,
      ru: /[Пп]анел[а-яё]+ \*\*Дизайн\*\*[^:.\n]*: ([^.]*)\./,
    };
    for (const edition of Object.keys(lists) as Edition[]) {
      const list = claim(edition, lists[edition])[1]!.toLowerCase();
      let from = 0;
      for (const name of names[edition]) {
        const at = list.indexOf(name, from);
        expect(at, `${edition}: “${name}” after “${list.slice(0, from)}”`).toBeGreaterThanOrEqual(0);
        from = at + name.length;
      }
    }
  });

  it('names the viewer’s tabs, how many and in the order the tab bar shows them', () => {
    const labels: Record<Edition, Record<string, string>> = {
      en: DEFAULT_LABELS as unknown as Record<string, string>,
      es: spanish.default.Sandbox,
      ca: catalan.default.Sandbox,
      'zh-Hans': chinese.default.Sandbox,
      ar: arabic.default.Sandbox,
      ja: japanese.default.Sandbox,
      'pt-BR': portuguese.default.Sandbox,
      fr: french.default.Sandbox,
      de: german.default.Sandbox,
      it: italian.default.Sandbox,
      el: greek.default.Sandbox,
      ru: russian.default.Sandbox,
    };
    const COUNT: Record<Edition, string[]> = {
      en: ['four', 'five', 'six'],
      es: ['cuatro', 'cinco', 'seis'],
      ca: ['quatre', 'cinc', 'sis'],
      'zh-Hans': ['四', '五', '六'],
      ar: ['أربعة', 'خمسة', 'ستة'],
      ja: ['四', '五', '六'],
      'pt-BR': ['quatro', 'cinco', 'seis'],
      fr: ['quatre', 'cinq', 'six'],
      de: ['vier', 'fünf', 'sechs'],
      it: ['quattro', 'cinque', 'sei'],
      el: ['τέσσερις', 'πέντε', 'έξι'],
      ru: ['четыр', 'пят', 'шест'],
    };
    const said: Record<Edition, [RegExp, RegExp, RegExp]> = {
      en: [/shows the same layout in (\w+) tabs: ([^.]*)\./, /, | and /, /^## The (\w+) views$/m],
      es: [/muestra la misma maquetación en (\w+) pestañas: ([^.]*)\./, /, | y /, /^## Las (\w+) vistas$/m],
      ca: [/mostra la mateixa maquetació en (\w+) pestanyes: ([^.]*)\./, /, | i /, /^## Les (\w+) vistes$/m],
      'zh-Hans': [/用(.)个标签页显示同一个版面：([^。]*)。/, /、|和/, /^## (.)种视图$/m],
      ar: [/تعرض الإخراج نفسه في (\S+) تبويبات: ([^.]*)\./, / و/, /^## العروض ال(\S+)$/m],
      ja: [/同じ版面を(.)つのタブで表示する：([^。]*)。/, /、/, /^## (.)つのビュー$/m],
      'pt-BR': [/mostra a mesma diagramação em (\w+) abas: ([^.]*)\./, /, | e /, /^## As (\w+) visualizações$/m],
      fr: [/montre la même mise en page dans (\w+) onglets\u00a0: ([^.]*)\./, /, | et /, /^## Les (\w+) vues$/m],
      de: [/zeigt dasselbe Layout in (\p{L}+) Tabs: ([^.]*)\./u, /, | und /, /^## Die (\p{L}+) Ansichten$/mu],
      it: [/mostra la stessa impaginazione in (\w+) schede: ([^.]*)\./, /, | ed? /, /^## Le (\w+) viste$/m],
      el: [/δείχνει την ίδια σελιδοποίηση σε (\p{L}+) καρτέλες: ([^.]*)\./u, /, | και /, /^## Οι (\p{L}+) προβολές$/mu],
      ru: [/ту же вёрстку, вкладок в ней (четыр|пят|шест)[а-яё]*: ([^.]*)\./, /, | и /, /^## Все (четыр|пят|шест)[а-яё]* режимов просмотра$/m],
    };
    const count = (edition: Edition, word: string) => COUNT[edition].indexOf(word.toLowerCase()) + 4;
    for (const edition of Object.keys(said) as Edition[]) {
      const [sentence, separator, heading] = said[edition];
      const [, n, list] = claim(edition, sentence);
      expect(list!.split(separator), edition).toEqual(VIEWPORT_TABS.map((tab) => labels[edition][tab]));
      expect(count(edition, n!), edition).toBe(VIEWPORT_TABS.length);
      expect(count(edition, claim(edition, heading)[1]!), edition).toBe(VIEWPORT_TABS.length);
    }
  });

  it('says a mark keeps a full square only where the region’s defaults keep it', () => {
    // The guide's sentence is about the Chinese regions.
    type ChineseRegion = Exclude<CjkRegion, 'japan'>;
    const TAGS: Record<ChineseRegion, string> = { mainland: 'zh-Hans', taiwan: 'zh-Hant-TW', hongkong: 'zh-Hant-HK' };
    const fullSquare = (region: ChineseRegion): boolean => {
      const cjk = resolveCjkConfig(undefined, TAGS[region]);
      expect(cjk.region).toBe(region);
      return cjk.punctuationWidth === 'fullwidth' && !cjk.compressAdjacent && !cjk.trimLineStart;
    };
    const regions: Record<Edition, Record<ChineseRegion, string>> = {
      en: { mainland: 'mainland', taiwan: 'Taiwan', hongkong: 'Hong Kong' },
      es: { mainland: 'China continental', taiwan: 'Taiwán', hongkong: 'Hong Kong' },
      ca: { mainland: 'Xina continental', taiwan: 'Taiwan', hongkong: 'Hong Kong' },
      'zh-Hans': { mainland: '大陆', taiwan: '台湾', hongkong: '香港' },
      ar: { mainland: 'البر الصيني', taiwan: 'تايوان', hongkong: 'هونغ كونغ' },
      ja: { mainland: '中国大陸', taiwan: '台湾', hongkong: '香港' },
      'pt-BR': { mainland: 'China continental', taiwan: 'Taiwan', hongkong: 'Hong Kong' },
      fr: { mainland: 'Chine continentale', taiwan: 'Taïwan', hongkong: 'Hong Kong' },
      de: { mainland: 'Festland', taiwan: 'Taiwan', hongkong: 'Hongkong' },
      it: { mainland: 'Cina continentale', taiwan: 'Taiwan', hongkong: 'Hong Kong' },
      el: { mainland: 'ηπειρωτική Κίνα', taiwan: 'Ταϊβάν', hongkong: 'Χονγκ Κονγκ' },
      ru: { mainland: 'материков', taiwan: 'Тайван', hongkong: 'Гонконг' },
    };
    // The sentence that says so, up to the mark that ends it.
    const sentences: Record<Edition, RegExp> = {
      en: /([^.]*)\bevery mark a full square\b/,
      es: /([^.]*)cada signo ocupa un cuadratín entero/,
      ca: /([^.]*)cada signe ocupa un quadratí sencer/,
      'zh-Hans': /([^。]*)的标点一律占一个字/,
      ar: /([^.]*)كل علامة (?:في )?مربع(?:ًا)? كامل/,
      ja: /([^。]*)ではすべての約物を全角で組/,
      'pt-BR': /([^.]*)cada sinal num quadrado inteiro/,
      fr: /([^.]*)chaque signe sur un carré entier/,
      de: /([^.]*)jedem Zeichen ein volles Quadrat/,
      it: /([^.]*)conserva ogni segno a quadrato pieno/,
      el: /([^.]*)κάθε σημείο σε ολόκληρο τετράγωνο/,
      ru: /([^.]*)кажд[а-яё]+ знак[а-яё]*[^.]*?(?:полн|цел)[а-яё]+ (?:квадрат|кругл)/,
    };
    for (const edition of Object.keys(sentences) as Edition[]) {
      const subject = claim(edition, sentences[edition])[1]!;
      for (const region of Object.keys(TAGS) as ChineseRegion[]) {
        expect(subject.includes(regions[edition][region]), `${edition}: ${region} in “${subject}”`).toBe(fullSquare(region));
      }
    }
  });

  it('claims for the Chinese edition only what its configuration sets', () => {
    const config = createPostextGuideConfig('zh-Hans');
    const cjk = resolveCjkConfig(config.cjk, config.locale);
    const chapters = config.headings?.levels?.find((l) => l.level === 1)?.numberingTemplate ?? '';
    const figure = config.resourceTypes?.find((t) => t.id === 'figure');
    const uses = {
      grid: cjk.grid.enabled,
      pageNumbers: /chinese|cjk/.test(config.page?.pageNumbering?.format ?? ''),
      chapters: /\{1:[一二三四五六七八九十]\}/.test(chapters),
      figures: figure?.name === '图' && figure.resetOn === 'h1',
    };
    const features: [keyof typeof uses, RegExp][] = [
      ['grid', /\bgrid\b|retícula|\bgrade\b|grille|Raster|griglia|πλέγμα|сетк|شبكة/],
      ['pageNumbers', /page numbers|folios|folis|fólios|numéros de page|Paginas|Seitenzahlen|i folio|numeri di pagina|αριθμ\S* σελίδ|номер\S* страниц|колонцифр|أرقام (?:ال)?صفح|ترقيم (?:ال)?صفح/],
      ['chapters', /\bchapters\b|capítulos|capítols|chapitres|\bKapitel\b|capitoli|κεφάλαια|глав|فصول/],
      ['figures', /\bfigures\b|figuras|Abbildungen|εικόνες|рисунк|أشكال/],
    ];
    const sentences: Partial<Record<Edition, RegExp>> = {
      en: /The Chinese edition of this guide ([^.]*)\./,
      es: /La edición china de esta guía ([^.]*)\./,
      ca: /L'edició xinesa d'aquesta guia ([^.]*)\./,
      ar: /(?:الطبعة|النسخة) الصينية من هذا الدليل ([^.]*)\./,
      'pt-BR': /A edição chinesa deste guia ([^.]*)\./,
      fr: /L’édition chinoise de ce guide ([^.]*)\./,
      de: /Die chinesische Ausgabe dieses Leitfadens ([^.]*)\./,
      it: /L’edizione cinese di questa guida ([^.]*)\./,
      el: /Η κινεζική έκδοση αυτού του οδηγού ([^.]*)\./,
      ru: /Китайск[а-яё]+ [а-яё]+ этого руководства ([^.]*)\./,
    };
    for (const edition of Object.keys(sentences) as Edition[]) {
      const said = claim(edition, sentences[edition]!)[1]!;
      // “All of it”: everything the paragraph lists.
      if (/\ball of it\b|lo usa todo|ho fa servir tot|usa tudo|utilise tout|nutzt alles|usa tutto|τα χρησιμοποιεί όλα|использует всё/.test(said)) expect(Object.values(uses).every(Boolean), `${edition}: “${said}”`).toBe(true);
      for (const [feature, words] of features) {
        if (words.test(said)) expect(uses[feature], `${edition}: ${feature} in “${said}”`).toBe(true);
      }
    }
  });

  it('claims for the Japanese edition only what its configuration sets', () => {
    const config = createPostextGuideConfig('ja');
    const md = DEFAULT_MARKDOWN_JA;
    const pt = (d: { value: number; unit: string } | undefined) => (d?.unit === 'pt' ? d.value : NaN);
    // 一段三十四字: the tier holds that many body characters, the gutter less
    // than one more.
    const chars = kanjiNumber(claim('ja', /一段([〇一二三四五六七八九十]+)字/)[1]!);
    const body = pt(config.bodyText!.fontSize as { value: number; unit: string });
    const tier = (((280 - 24 - 22) - (config.layout!.gutterWidth as { value: number }).value) / 2) * (72 / 25.4);
    expect(Math.floor(tier / body + 1e-6), 'characters down a tier').toBe(chars);
    // 三行取り、三字下げ for the section headings.
    const [, lines, indent] = claim('ja', /節見出しは([一二三四五]+)行取り、([一二三四五]+)字下げ/);
    const h2 = config.headings!.levels!.find((l) => l.level === 2)!;
    expect(h2.lineSpan).toBe(kanjiNumber(lines!));
    expect(h2.indent).toEqual({ value: kanjiNumber(indent!), unit: 'em' });
    // A heading may close the last column of an even page.
    expect(md).toMatch(/偶数ページの最後の段だけは[^。]*見出しで終わってよい/);
    expect(config.headings!.keepWithNextSpread).toBe(true);
    // Running heads: the book on even pages, the chapter on odd ones, and
    // Arabic folios at the foot.
    expect(md).toMatch(/偶数ページには書名を、[^。]*奇数ページには章の番号と章題を[^。]*ノンブルはアラビア数字で/);
    const header = config.header!.elements.filter((e) => e.kind === 'text') as { content: string; parity?: string }[];
    expect(header.find((e) => e.parity === 'even')?.content).toBe('Postext入門');
    expect(header.find((e) => e.parity === 'odd')?.content).toBe('{chapterNumber}　{chapterTitle}');
    expect(config.page?.pageNumbering?.format).toBe('decimal');
    // One-em paragraph indent.
    expect(config.bodyText?.firstLineIndent).toEqual({ value: 1, unit: 'em' });
  });

  it('lists every language the interface comes in', () => {
    // The site's locales, as its language switcher offers them.
    const site = Object.keys(siteLocales.LOCALE_INFO);
    const names: Record<Edition, Record<string, string>> = {
      en: { en: 'English', es: 'Spanish', ca: 'Catalan', pt: 'Brazilian Portuguese', zh: 'Simplified Chinese', ja: 'Japanese', ar: 'Arabic', fr: 'French', de: 'German', it: 'Italian', el: 'Greek', ru: 'Russian' },
      es: { en: 'inglés', es: 'español', ca: 'catalán', pt: 'portugués de Brasil', zh: 'chino simplificado', ja: 'japonés', ar: 'árabe', fr: 'francés', de: 'alemán', it: 'italiano', el: 'griego', ru: 'ruso' },
      ca: { en: 'anglès', es: 'castellà', ca: 'català', pt: 'portuguès del Brasil', zh: 'xinès simplificat', ja: 'japonès', ar: 'àrab', fr: 'francès', de: 'alemany', it: 'italià', el: 'grec', ru: 'rus' },
      'zh-Hans': { en: '英文', es: '西班牙文', ca: '加泰罗尼亚文', pt: '巴西葡萄牙文', zh: '简体中文', ja: '日文', ar: '阿拉伯文', fr: '法文', de: '德文', it: '意大利文', el: '希腊文', ru: '俄文' },
      ar: { en: 'الإنجليزية', es: 'الإسبانية', ca: 'الكتالانية', pt: 'البرتغالية البرازيلية', zh: 'الصينية المبسّطة', ja: 'اليابانية', ar: 'العربية', fr: 'الفرنسية', de: 'الألمانية', it: 'الإيطالية', el: 'اليونانية', ru: 'الروسية' },
      ja: { en: '英語', es: 'スペイン語', ca: 'カタルーニャ語', pt: 'ブラジル・ポルトガル語', zh: '簡体字中国語', ja: '日本語', ar: 'アラビア語', fr: 'フランス語', de: 'ドイツ語', it: 'イタリア語', el: 'ギリシャ語', ru: 'ロシア語' },
      'pt-BR': { en: 'inglês', es: 'espanhol', ca: 'catalão', pt: 'português do Brasil', zh: 'chinês simplificado', ja: 'japonês', ar: 'árabe', fr: 'francês', de: 'alemão', it: 'italiano', el: 'grego', ru: 'russo' },
      fr: { en: 'anglais', es: 'espagnol', ca: 'catalan', pt: 'portugais du Brésil', zh: 'chinois simplifié', ja: 'japonais', ar: 'arabe', fr: 'français', de: 'allemand', it: 'italien', el: 'grec', ru: 'russe' },
      de: { en: 'Englisch', es: 'Spanisch', ca: 'Katalanisch', pt: 'brasilianisches Portugiesisch', zh: 'vereinfachtes Chinesisch', ja: 'Japanisch', ar: 'Arabisch', fr: 'Französisch', de: 'Deutsch', it: 'Italienisch', el: 'Griechisch', ru: 'Russisch' },
      it: { en: 'inglese', es: 'spagnolo', ca: 'catalano', pt: 'portoghese del Brasile', zh: 'cinese semplificato', ja: 'giapponese', ar: 'arabo', fr: 'francese', de: 'tedesco', it: 'italiano', el: 'greco', ru: 'russo' },
      el: { en: 'αγγλικά', es: 'ισπανικά', ca: 'καταλανικά', pt: 'πορτογαλικά Βραζιλίας', zh: 'απλοποιημένα κινεζικά', ja: 'ιαπωνικά', ar: 'αραβικά', fr: 'γαλλικά', de: 'γερμανικά', it: 'ιταλικά', el: 'ελληνικά', ru: 'ρωσικά' },
      ru: { en: 'по-английски', es: 'по-испански', ca: 'по-каталански', pt: 'по-бразильски португальски', zh: 'по-китайски (упрощённый)', ja: 'по-японски', ar: 'по-арабски', fr: 'по-французски', de: 'по-немецки', it: 'по-итальянски', el: 'по-гречески', ru: 'по-русски' },
    };
    const lists: Record<Edition, RegExp> = {
      en: /The interface speaks ([^;.]*)/,
      es: /La interfaz está en ([^;.]*)/,
      ca: /La interfície està en ([^;.]*)/,
      'zh-Hans': /界面有([^，。]*)种语言/,
      ar: /والواجهة متاحة (ب[^،.]*)/,
      ja: /画面の言語は([^。]*?)で、/,
      'pt-BR': /A interface está em ([^;.]*)/,
      fr: /L’interface parle ([^;.]*)/,
      de: /Die Oberfläche spricht ([^;.]*)/,
      it: /L’interfaccia parla ([^;.]*)/,
      el: /Η διεπαφή μιλά ([^;.]*)/,
      ru: /Интерфейс говорит ([^;.]*)/,
    };
    for (const edition of Object.keys(lists) as Edition[]) {
      const list = claim(edition, lists[edition])[1]!;
      expect(Object.keys(names[edition]).sort(), edition).toEqual([...site].sort());
      for (const locale of site) expect(list, `${edition}: ${locale}`).toContain(names[edition][locale]);
    }
  });

  it('names the Japanese interface’s panels, groups and controls by their labels', () => {
    const md = DEFAULT_MARKDOWN_JA;
    const ja = japanese.default.Sandbox;
    const en = DEFAULT_LABELS as unknown as Record<string, string>;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('ja', /八つのパネルを切り替える。([^。]*)で、最後のパネル/)[1]!;
    expect(tour.split('、').map((name) => name.replace(/\*\*/g, ''))).toEqual(panels.map((key) => ja[key]));
    // Every “**…**パネル” is a panel and every “**…**グループ” a group of
    // the Design panel.
    const panelNames = new Set(panels.map((key) => ja[key]));
    for (const [, name] of md.matchAll(/\*\*([^*]+)\*\*パネル/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => ja[g.labelKey]));
    for (const [, name] of md.matchAll(/\*\*([^*]+)\*\*グループ/g)) expect(groupNames.has(name!), name).toBe(true);
    // The controls the tries and the tour name, in bold as the interface
    // writes them (a label's closing … stays outside the bold, where
    // CommonMark lets the emphasis close).
    const controls = [
      'presetReloadActive', 'settingsGroupWriting', 'settingsGroupAdvanced', 'debugLooseLines', 'settingsGroupHeadings', 'balanceColumns',
      'citationsSection', 'settingsOverriddenOnly', 'projectsGroupMine', 'presetsGroup', 'presetDuplicate', 'folioResetView', 'folioSaveView',
    ];
    for (const key of controls) {
      const label = ja[key]!;
      const bold = label.endsWith('…') ? `**${label.slice(0, -1)}**…` : `**${label}**`;
      expect(md, key).toContain(bold);
    }
    expect(md).toContain(`「${ja.warningsCjkLooseLineTitle}」`);
    // And none of them, nor a panel, under its English name.
    for (const key of [...panels, ...controls, 'warningsCjkLooseLineTitle']) {
      const english = en[key]!.replace(/…$/, '');
      expect(md.includes(`**${english}`) || md.includes(`${english}（`), `${key}: “${english}”`).toBe(false);
    }
  });

  it('names the Brazilian Portuguese interface’s panels and groups by their labels', () => {
    const md = DEFAULT_MARKDOWN_PT_BR;
    const pt = portuguese.default.Sandbox;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('pt-BR', /alterna entre oito painéis: ([^.]*?), este último/)[1]!;
    expect(tour.split(/, | e /)).toEqual(panels.map((key) => pt[key]));
    // Every “painel **…**” is a panel and every “grupo **…**” a group of
    // the Design panel.
    const panelNames = new Set(panels.map((key) => pt[key]));
    for (const [, name] of md.matchAll(/painel \*\*([^*]+)\*\*/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => pt[g.labelKey]));
    for (const [, name] of md.matchAll(/grupo \*\*([^*]+)\*\*/g)) expect(groupNames.has(name!), name).toBe(true);
  });

  it('names the French interface’s panels and groups by their labels', () => {
    const md = DEFAULT_MARKDOWN_FR;
    const fr = french.default.Sandbox;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('fr', /bascule entre huit panneaux\u00a0: ([^.]*?), ce dernier/)[1]!;
    expect(tour.split(/, | et /)).toEqual(panels.map((key) => fr[key]));
    // Every “panneau **…**” is a panel and every “groupe **…**” a group of
    // the Design panel.
    const panelNames = new Set(panels.map((key) => fr[key]));
    for (const [, name] of md.matchAll(/panneau \*\*([^*]+)\*\*/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => fr[g.labelKey]));
    for (const [, name] of md.matchAll(/groupe \*\*([^*]+)\*\*/g)) expect(groupNames.has(name!), name).toBe(true);
  });

  it('names the German interface’s panels and groups by their labels', () => {
    const md = DEFAULT_MARKDOWN_DE;
    const de = german.default.Sandbox;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('de', /wechselt zwischen acht Bedienfeldern – ([^.]*?), das letzte/)[1]!;
    expect(tour.split(/, | und /)).toEqual(panels.map((key) => de[key]));
    // Every “Bedienfeld **…**” is a panel and every “Gruppe **…**” a group
    // of the Design panel.
    const panelNames = new Set(panels.map((key) => de[key]));
    for (const [, name] of md.matchAll(/Bedienfeld(?:e?s)? \*\*([^*]+)\*\*/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => de[g.labelKey]));
    for (const [, name] of md.matchAll(/Gruppe \*\*([^*]+)\*\*/g)) expect(groupNames.has(name!), name).toBe(true);
  });

  it('names the Italian interface’s panels and groups by their labels', () => {
    const md = DEFAULT_MARKDOWN_IT;
    const labels = italian.default.Sandbox;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('it', /da un pannello all’altro tra otto: ([^.]*?), quest’ultimo/)[1]!;
    expect(tour.split(/, | e /)).toEqual(panels.map((key) => labels[key]));
    // Every “pannello **…**” is a panel and every “gruppo **…**” a group of
    // the Design panel.
    const panelNames = new Set(panels.map((key) => labels[key]));
    for (const [, name] of md.matchAll(/pannello \*\*([^*]+)\*\*/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => labels[g.labelKey]));
    for (const [, name] of md.matchAll(/gruppo \*\*([^*]+)\*\*/g)) expect(groupNames.has(name!), name).toBe(true);
  });

  it('names the Greek interface’s panels and groups by their labels', () => {
    const md = DEFAULT_MARKDOWN_EL;
    const labels = greek.default.Sandbox;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('el', /εναλλάσσει οκτώ πάνελ – ([^.]*?), ο τελευταίος/)[1]!;
    expect(tour.split(/, | και /)).toEqual(panels.map((key) => labels[key]));
    // Every “πάνελ **…**” is a panel and every “ομάδα **…**” a group of
    // the Design panel; a panel is never a πίνακας, the word for a table.
    const panelNames = new Set(panels.map((key) => labels[key]));
    for (const [, name] of md.matchAll(/πάνελ \*\*([^*]+)\*\*/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => labels[g.labelKey]));
    for (const [, name] of md.matchAll(/ομάδα \*\*([^*]+)\*\*/g)) expect(groupNames.has(name!), name).toBe(true);
    for (const name of panelNames) expect(md, name).not.toMatch(new RegExp(`πίνακ\\p{L}* \\**${name}`, 'u'));
  });

  it('names the Russian interface’s panels and groups by their labels', () => {
    const md = DEFAULT_MARKDOWN_RU;
    const labels = russian.default.Sandbox;
    // The activity bar's panels, in its order (`ActivityBar.tsx`).
    const panels = ['navBooks', 'navChapters', 'navManuscript', 'navResources', 'navFonts', 'navDesign', 'navCover', 'navWarnings'];
    const tour = claim('ru', /(?:восемь|восьми|восемью) панел[а-яё]+[^.]*?(Книги[^.]*?)(?:, (?:на|у|в)? ?последн|;|\)|\u00a0—|\.)/)[1]!;
    expect(tour.split(/, | и /)).toEqual(panels.map((key) => labels[key]));
    // Every “панель **…**” is a panel and every “группа **…**” a group of
    // the Design panel.
    const panelNames = new Set(panels.map((key) => labels[key]));
    for (const [, name] of md.matchAll(/панел[а-яё]* \*\*([^*]+)\*\*/g)) expect(panelNames.has(name!), name).toBe(true);
    const groupNames = new Set(SETTINGS_GROUPS.map((g) => labels[g.labelKey]));
    for (const [, name] of md.matchAll(/групп[а-яё]* \*\*([^*]+)\*\*/g)) expect(groupNames.has(name!), name).toBe(true);
  });

  it('describes the book in 3D as the Folio settings set it', () => {
    // Paper weight, stock, binding, surface and light, as the chapter on the
    // Folio view states them.
    const said: Record<Edition, [RegExp, RegExp, RegExp, RegExp, RegExp]> = {
      en: [/This guide is bound as ([^.]*)\./, /perfect bound/, /coated gloss paper of (\d+) grams/, /felt/, /studio light/],
      es: [/Esta guía está encuadernada en ([^.]*)\./, /rústica fresada/, /estucado brillo de (\d+) gramos/, /fieltro/, /luz de estudio/],
      ca: [/Aquesta guia està enquadernada en ([^.]*)\./, /rústica fresada/, /estucat brillant de (\d+) grams/, /feltre/, /llum d'estudi/],
      'zh-Hans': [/本指南设为([^。]*)。/, /无线胶装/, /(\d+)g\/m²的光面铜版纸/, /毛毡/, /摄影棚光照/],
      // The Arabic interface's words (messages/ar.json): تجليد بالغراء, مطلي لامع, لبّاد, استوديو.
      ar: [/(هذا الدليل غلاف ورقي[^.\n]*)\./, /تجليد بالغراء/, /مطلي لامع[^.\d٠-٩]*([\d٠-٩]+) غرام/, /لبّاد|لباد/, /استوديو/],
      ja: [/本ガイドは([^。]*)。/, /無線綴じ/, /坪量([〇一二三四五六七八九十百]+)グラムのグロスコート紙/, /フェルト/, /スタジオの照明/],
      'pt-BR': [/Este guia está encadernado como ([^.]*)\./, /brochura colada/, /couché brilho de (\d+) gramas/, /feltro/, /luz de estúdio/],
      fr: [/Ce guide est relié ([^.]*)\./, /dos carré collé/, /couché brillant de (\d+) grammes/, /feutre/, /lumière de studio/],
      de: [/Dieser Leitfaden ist als ([^.]*)\./, /klebegebunden/, /glänzend gestrichenem Papier von (\d+) Gramm/, /Filz/, /Studiolicht/],
      it: [/Questa guida è una brossura ([^.]*)\./, /fresata/, /patinata lucida da (\d+) grammi/, /feltro/, /luce da studio/],
      el: [/Αυτός ο οδηγός είναι δεμένος ως ([^.]*)\./, /κολλητός/, /γυαλιστερό χαρτί (\d+) γραμμαρίων/, /τσόχα/, /φωτισμό στούντιο/],
      ru: [/Это руководство скреплено как ([^.]*)\./, /КБС/, /мелованной глянцевой бумаге в\s(\d+)\sграммов/, /фетр/, /студи/],
    };
    for (const edition of Object.keys(said) as Edition[]) {
      const [sentence, binding, paper, surface, light] = said[edition];
      const text = claim(edition, sentence)[1]!;
      expect(text, edition).toMatch(binding);
      // Bound as its first print version, the perfect-bound paperback (#1678).
      expect(GUIDE_FOLIO.binding?.type).toBeUndefined();
      expect(folioOfBook(createPostextGuideConfig('en'))?.binding?.type).toBe('paperback');
      expect(numberOf(text.match(paper)?.[1]), edition).toBe(GUIDE_FOLIO.paper?.grammage);
      expect(GUIDE_FOLIO.paper?.type).toBe('coatedGloss');
      expect(text, edition).toMatch(surface);
      expect(GUIDE_FOLIO.surface?.type).toBe('felt');
      expect(text, edition).toMatch(light);
      expect(GUIDE_FOLIO.lighting?.environment).toBe('studio');
    }
    expect(createPostextGuideConfig('en').folio).toEqual(GUIDE_FOLIO);
  });

  it('gives the HTML view’s vertical lines the length it sets them to', () => {
    // A vertical book in the HTML view, paged: its lines follow the height
    // of the viewer's page and nothing of the screen's width.
    const paragraph = '此開卷第一回也。作者自云：因曾歷過一番夢幻之後，故將真事隱去，而借「通靈」之說，撰此《石頭記》一書也。'.repeat(6);
    const base: PostextConfig = { locale: 'zh-Hant', layout: { layoutType: 'single', writingMode: 'vertical-rl' } };
    const linesAt = (screenWidth: number, screenHeight: number): string[] => {
      const config = buildHtmlConfigOverride(base, {
        fontScale: 1, columnMode: 'multi', pageWidthPx: screenWidth, layoutType: 'single',
        viewportHeightPx: screenHeight, locale: 'en', optimalLineBreaking: false,
      });
      const doc = buildDocument({ markdown: paragraph }, config);
      return doc.blocks.filter((b) => b.type === 'paragraph').flatMap((b) => b.lines.map((l) => l.text));
    };
    const lines = linesAt(600, 500);
    expect(lines.length).toBeGreaterThan(2);
    expect(linesAt(1200, 500)).toEqual(lines);
    expect(linesAt(600, 900)[0]!.length).toBeGreaterThan(lines[0]!.length);

    // The clause in the paragraph on vertical books.
    const vertical = "`layout\\.writingMode: 'vertical-rl'`[^\\n]*?";
    const clauses: Record<Edition, [RegExp, RegExp, RegExp]> = {
      en: [new RegExp(`${vertical}the HTML view ([^;.]*)`), /\bheight\b/, /\bwidth\b/],
      es: [new RegExp(`${vertical}la vista HTML ([^;.]*)`), /\baltura\b/, /\bancho\b/],
      ca: [new RegExp(`${vertical}la vista HTML ([^;.]*)`), /alçada/, /amplada/],
      'zh-Hans': [new RegExp(`${vertical}HTML视图([^；。，]*)`), /高度/, /宽度/],
      ar: [new RegExp(`${vertical}(?:عرض|معاينة) HTML ([^؛;.]*)`), /ارتفاع/, /عرض/],
      ja: [new RegExp(`${vertical}HTMLビュー([^、。]*)`), /高さ/, /幅/],
      'pt-BR': [new RegExp(`${vertical}a visualização HTML ([^;.]*)`), /\baltura\b/, /\blargura\b/],
      fr: [new RegExp(`${vertical}la vue HTML ([^;.]*)`), /\bhauteur\b/, /\blargeur\b/],
      de: [new RegExp(`${vertical}die HTML-Ansicht ([^;.]*)`), /Höhe/, /Breite/],
      it: [new RegExp(`${vertical}la vista HTML ([^;.]*)`), /altezza/, /larghezza/],
      el: [new RegExp(`${vertical}η προβολή HTML ([^;.]*)`), /ύψος/, /πλάτος/],
      ru: [new RegExp(`${vertical}HTML делит ([^;.]*)`), /высот/, /ширин/],
    };
    for (const edition of Object.keys(clauses) as Edition[]) {
      const [sentence, height, width] = clauses[edition];
      const said = claim(edition, sentence)[1]!;
      expect(said, edition).toMatch(height);
      expect(said, edition).not.toMatch(width);
    }
  });
});
