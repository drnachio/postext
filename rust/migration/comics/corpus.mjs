// The repository holds the authored scripts, including translations.
// Read them unchanged. Publish their digests, never their art or dialogue.
import { readFileSync, readdirSync } from 'node:fs';

const root = new URL('../../../', import.meta.url);

export const scripts = [
  'balloon-kinds', 'comic-double-spread', 'comic-epub-guided-view', 'comic-page-splitters',
  'manga-action-slants', 'manga-right-to-left', 'newspaper-daily-strip', 'one-page-six-languages',
  'pepper-and-carrot-page', 'splash-inset-broken-border', 'tebeo-album-page', 'yonkoma',
];

const controls = {
  'supplementary': '𐐷 🌅\n\n:::page{split="45 | *"}\n::panel{art=lamp}\nana: A**b**🌘é.\n::panel\nsfx: おと！\n:::\n\nEnd.',
  'missing': ':::strip{split="* / [* | *]" width="62%"}\n::panel{art=absent}\nnote: verify\n::panel\nsfx: fire!\n:::',
  'empty': ':::page\n:::',
  'implicit': ':::page{spread}\ncaption: At the quay.\nana: **Yes**\n:::',
  'stray': ':::strip\nA loose line\n::panel\nNot a speaker\nana{whisper}: Hush!\n:::',
  'open': ':::page{split="60|70"}\n::panel\ncat: End\n::panel',
  'rtl': ':::page{direction=rtl split="35~45 | *"}\n::panel\nليلى: نعم؟\n::panel\nصوت{at=top-start}: \u200fهل تسمعني؟\n:::',
  'vertical': ':::page\n::panel\nアキ{vertical}：もしもし！\n効果音：ザーッ\n:::',
  'continuation': ':::page\r\n::panel\r\nana: Wait.\r\n  Go back.\\\r\n\tReally.\r\nben: Fine.\r\n:::',
  'markup': ':::page\n::panel\nana{say join at="65% 20%" to=".2 .4"}: **Yes**… *no* `code`\n:::',
  'marked': 'An :index[entry] here.\n\n:::page\n::panel\n<!-- Delayed -->\nana: Go <!--secret-->now.\n\nben: **Now!**\n:::',
  'text': ':::page{split="* | *"}\n::panel{text}\n# Title\n\nA whole paragraph.\n::panel{art=absent}\nana: Hello\n:::',
  'strip-text': 'Before.\n\n:::strip{split="* | 54" aspect=3}\n::panel{text}\nRiver *lights*.\n::panel\nana: Over there!\n:::\n\nAfter.',
  'spread-text': ':::page{spread split="* | *"}\n::panel{text}\nLeft page.\n::panel{text}\nRight page.\n:::',
  'bad-split': ':::page{split="bad / 82 [45 | 66 | *"}\n::panel\nx: What?\n:::',
  'several': 'Start\n\n:::page\n::panel\nx: Hello\n:::\n\n:::strip\n::panel\nx: Goodbye\n:::\n',
  'quoted': '~~~text\n:::page\n::panel\nx: Example.\n:::\n~~~\n\n:::paragraphs\nA paragraph.\n:::',
};

export function* sources() {
  for (const [name, text] of Object.entries(controls)) yield {key: 'case/' + name, text};
  for (const recipe of scripts) {
    const dir = new URL('cookbook/' + recipe + '/', root);
    for (const file of readdirSync(dir).filter(name => /^content\..+\.md$/.test(name)).sort()) {
      yield {key: recipe + '/' + file, text: readFileSync(new URL(file, dir), 'utf8')};
    }
  }
  const episodes = new URL('apps/web/public/presets/pepper-carrot/chapters/',root);
  for (const lang of readdirSync(episodes, {withFileTypes: true}).filter(d => d.isDirectory()).map(d => d.name).sort()) {
    const url = new URL(lang + '/01-episode-8.md', episodes);
    yield {key: 'episode/' + lang, text: readFileSync(url, 'utf8')};
  }
}

// Include malformed and zero-area inputs, precision near a half-tenth,
// a discretionary percent sign, omitted stars and implicit sublists.
export function* grids(splits) {
  const cases = new Set([
    '', ' ', '*', '34 / *', '30 [30 | 20 | *] / *', '45 | * [20 / 40 / *]', '10/20/*/*',
    '33.333%~22% / 19.25~18 / *', '[* | *] / [15 | * | 35]', ' 35. | .5 | * ', '0 / 0 / 0',
    '12 / 15 / * / 8', '*/*/*', '* | * | * | * | *', '0~60 / 75~5 / *',
    '100/*', '80 / 80 / *', '98~6 | 14~100', '90%~40 / 5~15% / *', '4.9~95% | * | 4.9',
    '20 / / 45 | *', '40~ / *', '*|', '[ [ * | * ] / * ]', '25[45 / *] / 75',
    '35 / [40 | *', 'splash', '34 | 12x | *', '🍎 | 43 / 70', '* ] | 40', '10\u00a0|\u3000*',
    '/ [] /', '25 | [35 / 25 / * [* | 2 | *]]', '45~19/33~55/22~26',
    '30 | [35 / [* | *] / *] | [* / 30]', Array(21).fill('*').join('/'),
    ...[...splits].sort(),
  ]);
  let i = 0;
  for (const split of cases) yield {key:'grid/' + (++i), split};
}

export const frame = {x: 18.5, y: 25.25, width: 476.25, height: 610.75};
export const bleedBox = {x: -6, y: -7.5, width: 534, height: 688};
export const geometry = [
  {direction: 'ltr', gutter: {rows: 0, columns: 0}},
  {direction: 'ltr', gutter: {rows: 6.25, columns: 9.5}},
  {direction: 'rtl', gutter: {rows: 13, columns: 4}},
  {direction: 'rtl', gutter: {rows: 7.5, columns: 5.25}, bleed: ['top','right','bottom','left']},
].map(o => ({...o, frame, bleedBox}));
