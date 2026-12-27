// The mixed-direction specimens of #2412 and #2417, written by a command and
// read back as assistive technology reads them.
//
//   bidi-publication.ts write FOLDER              the four books and their settings
//   bidi-publication.ts read FILE.pdf...          one JSON line for each file
//   bidi-publication.ts compare DIR_1.x DIR_RUST  the files of both folders
//
// `read` gives the characters of the /ToUnicode maps of each script, the
// /ActualText spans, the structure tree with its text and languages, and what
// Poppler reads. `compare` tells what differs and exits with 1 if it does.
// `write` needs fontTools and `read` Poppler. Run it with the `bun` of packages/postext-cli after `pnpm build`.
import { spawnSync } from 'node:child_process';
import { Buffer } from 'node:buffer';
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import { PDFDict, PDFDocument, PDFName, PDFRawStream, decodePDFRawStream } from '../../packages/postext-pdf/node_modules/pdf-lib';
import { CONFIG_VERSION } from '../../packages/postext/src/bundle/configVersion/rules';
import { allShows, readAloud, readStructTree, type ReadElem } from '../../packages/postext-pdf/src/__tests__/bidiReader';

const root = new URL('../../', import.meta.url).pathname;
const pt = (value: number) => ({ value, unit: 'pt' });
const EN = 'The greeting :rtl[السلام عليكم]{lang=ar} means peace be upon you, and :rtl[שלום עולם]{lang=he} means hello world; both stay in reading order.';
const AR = 'تُكْتَبُ ٱلْعَرَبِيَّةُ مِنَ ٱلْيَمِينِ إِلَى ٱلْيَسَارِ، وَيَبْقَى :ltr[Unicode 15.1]{lang=en} فِيهَا كَمَا هُوَ. صَدَرَ ٱلْكِتَابُ سَنَةَ 2024 فِي ١٢ فَصْلًا، وَفِيهِ :ltr[PDF/UA-1]{lang=en} وَجَدَاوِلُ وَصُوَرٌ كَثِيرَةٌ لِلْقُرَّاءِ.';
const HE = 'הספר נכתב מימין לשמאל, והמונח :ltr[PDF/UA-1]{lang=en} והשנה 2024 נשמרים בסדרם. כל מילה נקראת בסדר הנכון.';
const ROWS = [['English', 'العربية', 'עברית'], ['peace', 'سَلَامٌ', 'שָׁלוֹם'], ['book 2024', 'كِتَابٌ ٢٠٢٤', 'ספר 2024']];
const plain = (md: string) => md.replace(/:(?:rtl|ltr)\[([^\]]*)\]\{[^}]*\}/g, '$1');
const squeeze = (s: string) => s.normalize('NFC').replace(/\s+/g, ' ').trim();
const WRITTEN = [EN, AR, HE].map(plain).map(squeeze);

const text = ['# Mixed directions', EN, `:::paragraphs{dir=rtl lang=ar}\n${AR}\n:::`, `:::paragraphs{dir=rtl lang=he}\n${HE}\n:::`, '::resource{id="terms"}'].join('\n\n');
// One face with the three scripts, so that the choice of a face for each
// script does not take part: the Hebrew letters go into the Arabic face.
const MERGE = `
import os, sys
from fontTools import subset
from fontTools.merge import Merger
from fontTools.ttLib import TTFont
arabic, hebrew, out = sys.argv[1:]
face, options = TTFont(hebrew), subset.Options(layout_features=['*'], notdef_outline=True)
cut = subset.Subsetter(options)
cut.populate(unicodes=[*range(0x590, 0x600), *range(0xFB1D, 0xFB50)])
cut.subset(face)
face.save(out + '.part')
Merger().merge([arabic, out + '.part']).save(out)
os.remove(out + '.part')
`;
const HEBREW = root + 'packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansHebrew-Regular.ttf';
const FACES: Record<string, string> = {
  Amiri: 'apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf',
  'IBM Plex Sans Arabic': 'packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf',
};

function write(out: string) {
  for (const [family, file] of Object.entries(FACES)) for (const locale of ['en', 'ar']) {
    const dir = join(out, `${family.replace(/ /g, '')}-${locale}`);
    for (const d of ['chapters', 'fonts']) mkdirSync(join(dir, d), { recursive: true });
    const merged = spawnSync('python3', ['-c', MERGE, root + file, HEBREW, join(dir, 'fonts/face.ttf')], { encoding: 'utf8' });
    if (merged.status !== 0) throw new Error(`fontTools: ${merged.stderr}`);
    writeFileSync(join(dir, 'chapters/01.md'), text);
    writeFileSync(join(dir, 'preset.json'), JSON.stringify({
      version: 2, configVersion: CONFIG_VERSION, id: 'mixed', name: 'Mixed directions', locale, locales: [locale], chapters: { [locale]: [{ title: 'Mixed directions', file: 'chapters/01.md' }] },
      fonts: [{ name: family, variants: [400, 700].map((weight) => ({ weight, style: 'normal', file: 'fonts/face.ttf' })) }],
      resources: [{
        id: 'terms', typeId: 'table', kind: 'table', caption: 'Terms in three scripts.', altText: 'Terms in English, Arabic and Hebrew',
        table: { model: { headerRowCount: 1, rows: ROWS.map((row, r) => row.map((content) => ({ content, ...(r ? {} : { isHeader: true }) }))) } },
        placement: { position: 'here' },
      }],
      config: {
        page: { width: pt(360), height: pt(560), dpi: 72, margins: { top: pt(30), bottom: pt(30), left: pt(30), right: pt(30) } },
        locale, direction: locale === 'ar' ? 'rtl' : 'ltr', layout: { layoutType: 'single' }, header: { elements: [] }, footer: { elements: [] },
        headings: { fontFamily: family },
        bodyText: { fontFamily: family, fontSize: pt(12), lineHeight: pt(22), firstLineIndent: pt(0), textAlign: 'justify', kashida: 'auto', hyphenation: { enabled: false } },
      },
    }, null, 1));
  }
}

/** The characters that the /ToUnicode maps of the file give, by script. */
function maps(pdf: PDFDocument) {
  const seen = new Set<string>();
  let fonts = 0;
  const utf16 = (hex: string) => String.fromCharCode(...(hex.match(/.{4}/g) ?? []).map((h) => parseInt(h, 16)));
  for (const [, obj] of pdf.context.enumerateIndirectObjects()) {
    const map = obj instanceof PDFDict ? pdf.context.lookup(obj.get(PDFName.of('ToUnicode'))) : undefined;
    if (!(map instanceof PDFRawStream)) continue;
    fonts++;
    const body = new TextDecoder('latin1').decode(decodePDFRawStream(map).decode());
    for (const block of body.matchAll(/beginbfchar(.*?)endbfchar/gs)) for (const m of block[1]!.matchAll(/<[0-9a-f]+>\s*<([0-9a-f]+)>/gi)) seen.add(utf16(m[1]!));
    for (const block of body.matchAll(/beginbfrange(.*?)endbfrange/gs)) for (const m of block[1]!.matchAll(/<([0-9a-f]+)>\s*<([0-9a-f]+)>\s*(?:<([0-9a-f]+)>|\[(.*?)\])/gis)) {
      if (m[4] !== undefined) for (const h of m[4].matchAll(/<([0-9a-f]+)>/gi)) seen.add(utf16(h[1]!));
      else for (let i = 0; i <= parseInt(m[2]!, 16) - parseInt(m[1]!, 16); i++) {
        const s = utf16(m[3]!);
        seen.add(s.slice(0, -1) + String.fromCharCode(s.charCodeAt(s.length - 1) + i));
      }
    }
  }
  const of = (script: RegExp) => [...seen].filter((s) => script.test(s)).sort();
  return { fonts, arabic: of(/\p{Script_Extensions=Arabic}/u), hebrew: of(/\p{Script=Hebrew}/u) };
}

const outline = (e: ReadElem): unknown => [e.type, e.lang ?? '', e.scope ?? '', ...e.kids.flatMap((k) => ('mcid' in k ? [] : [outline(k)]))];
const elements = (e: ReadElem): ReadElem[] => [e, ...e.kids.flatMap((k) => ('mcid' in k ? [] : elements(k)))];
/** Each piece of text with the language it is read in. */
const tongues = (e: ReadElem, lang: string): string[] => {
  const here = e.lang ?? lang;
  return e.kids.flatMap((k) => ('mcid' in k ? k.shows.filter((s) => /\p{L}/u.test(s.text)).map((s) => {
    const script = /\p{Script=Arabic}/u.test(s.text) ? 'ar' : /\p{Script=Hebrew}/u.test(s.text) ? 'he' : 'latin';
    return `${script} as ${here}`;
  }) : tongues(k, here)));
};

/** `bidiReader` reads /ActualText in hexadecimal: write the strings in
 *  parentheses of the page contents that way (in memory only). */
function hexadecimal(pdf: PDFDocument) {
  for (const page of pdf.getPages()) {
    const at = page.node.Contents();
    if (!(at instanceof PDFRawStream)) continue;
    const text = Buffer.from(decodePDFRawStream(at).decode()).toString('latin1');
    const found = text.replace(/\/ActualText \(((?:\\.|[^()\\])*)\)/gs, (_, s: string) => `/ActualText <FEFF${[...s.replace(/\\(.)/gs, '$1')].map((c) => c.charCodeAt(0).toString(16).padStart(4, '0')).join('')}>`);
    if (found !== text) page.node.set(PDFName.of('Contents'), pdf.context.register(pdf.context.flateStream(Buffer.from(found, 'latin1'))));
  }
}

async function read(file: string) {
  const pdf = await PDFDocument.load(readFileSync(file));
  hexadecimal(pdf);
  const tree = readStructTree(pdf);
  const all = elements(tree);
  const lang = String(pdf.catalog.get(PDFName.of('Lang')) ?? '').replace(/^\(|\)$/g, '');
  const said = (type: string) => all.filter((e) => e.type === type).map((e) => squeeze(readAloud(e)));
  const poppler = spawnSync('pdftotext', ['-enc', 'UTF-8', file, '-'], { encoding: 'utf8' }).stdout ?? '';
  const trim = (w: string) => w.replace(/^[.,;،]+|[.,;،]+$/g, '');
  const words = new Set(poppler.replace(/\p{Bidi_C}/gu, ' ').split(/\s+/).map(trim));
  let reversed = false;
  for (const [, obj] of pdf.context.enumerateIndirectObjects()) {
    if (obj instanceof PDFRawStream && !obj.dict.has(PDFName.of('Subtype')) && new TextDecoder('latin1').decode(decodePDFRawStream(obj).decode()).includes('ReversedChars')) reversed = true;
  }
  const shows = allShows(tree);
  return {
    file: basename(file), lang, unicode: maps(pdf),
    // The spans of replacement text, and those with a tatweel nobody wrote.
    spans: shows.filter((s) => s.kind === 'actual').map((s) => s.text), kashida: shows.filter((s) => s.text.includes('\u0640')).length,
    tree: outline(tree), tongues: [...new Set(tongues(tree, lang))].sort(), title: said('H1'), paragraphs: said('P'), cells: [...said('TH'), ...said('TD')], caption: said('Caption'),
    asWritten: WRITTEN.every((w) => said('P').includes(w)) && ROWS.flat().every((w) => [...said('TH'), ...said('TD')].includes(squeeze(w))),
    reversedChars: reversed, poppler: squeeze(poppler),
    popplerMissing: [...EN_WORDS].filter((w) => !words.has(w)),
  };
}
// Not the words of the vocalised Arabic paragraph: Poppler gives none of them as
// written, neither from the files of 1.x nor from the native ones.
const EN_WORDS = new Set([EN, HE, 'peace', 'book 2024', 'ספר 2024'].flatMap((t) => plain(t).split(/\s+/)).map((w) => w.replace(/^[.,;،]+|[.,;،]+$/g, '')).filter(Boolean));

const [what, ...rest] = process.argv.slice(2);
if (what === 'write') write(rest[0]!);
else if (what === 'read') for (const f of rest) console.log(JSON.stringify(await read(f)));
else if (what === 'compare') {
  let differs = 0;
  for (const name of readdirSync(rest[0]!).filter((n) => n.endsWith('.pdf')).sort()) {
    const [a, b] = [await read(join(rest[0]!, name)), await read(join(rest[1]!, name))] as Array<Record<string, unknown>>;
    const found = Object.keys(a!).filter((k) => JSON.stringify(a![k]) !== JSON.stringify(b![k]));
    differs += found.length;
    console.log(JSON.stringify({ name, asWritten: [a!.asWritten, b!.asWritten], popplerMissing: [a!.popplerMissing, b!.popplerMissing], differs: Object.fromEntries(found.map((k) => [k, [a![k], b![k]]])) }));
  }
  process.exitCode = differs ? 1 : 0;
} else throw new Error('write, read or compare');
