import { describe, expect, it } from 'vitest';
import { smartQuoteText } from '../../parse/quotes/text.js';
import { parseMarkdown, mapInlineSnippet, parseInlineSnippetSpans } from '../../parse/index.js';
import { quotePairsFor, resolveTypographyConfig, stripTypographyDefaults } from '../../defaults/text/typography.js';
import { resolveAllConfig } from '../../pipeline/config.js';
import { stripConfigDefaults } from '../../defaults/index.js';
import { buildDocument } from '../../pipeline/index.js';
import type { ResolvedQuotePairs } from '../../types.js';
import { installSizedStub } from '../vertical/stub.js';

installSizedStub();

const pairs = (tag: string): ResolvedQuotePairs => quotePairsFor(tag)!;
const set = (text: string, tag: string) => smartQuoteText(text, pairs(tag))?.text ?? text;
const NNBSP = String.fromCharCode(0x202f);

describe('typography.quotes (#1965)', () => {
  it('sets the pairs of each language', () => {
    expect(set('He said "it is \'late\' now".', 'en')).toBe('He said “it is ‘late’ now”.');
    expect(set('He said "it is \'late\' now".', 'en-GB')).toBe('He said ‘it is “late” now’.');
    expect(set('Er sagte "es ist \'spät\'".', 'de')).toBe('Er sagte „es ist ‚spät‘“.');
    expect(set('Powiedział "jest \'późno\'".', 'pl')).toBe('Powiedział „jest «późno»”.');
    expect(set('Řekl "je pozdě".', 'cs')).toBe('Řekl „je pozdě“.');
    expect(set('Han sa "det är sent".', 'sv')).toBe('Han sa ”det är sent”.');
    expect(set('Han sagde "det er sent".', 'da')).toBe('Han sagde »det er sent«.');
    expect(set('Он сказал "уже \'поздно\'".', 'ru')).toBe('Он сказал «уже „поздно“».');
    expect(set('Dijo "es tarde".', 'es')).toBe('Dijo «es tarde».');
    expect(set('"Hai"', 'ja')).toBe('「Hai」');
    expect(set('"ok"', 'zh-Hant')).toBe('「ok」');
    expect(set('"ok"', 'zh-Hans')).toBe('“ok”');
    expect(set('"Szia"', 'hu')).toBe('„Szia”');
  });

  it('sets a narrow no-break space inside French guillemets, replacing a space typed there', () => {
    expect(set('Il a dit "bonjour".', 'fr')).toBe(`Il a dit «${NNBSP}bonjour${NNBSP}».`);
    expect(set('Il a dit " bonjour ".', 'fr')).toBe(`Il a dit «${NNBSP}bonjour${NNBSP}».`);
    expect(set("C'est 'ça'.", 'fr')).toBe('C’est “ça”.');
    const edit = smartQuoteText('a "b" c', pairs('fr'))!;
    expect(edit.text.length).toBe(edit.from.length);
    expect(edit.from).toEqual([0, 1, 2, 2, 3, 4, 4, 5, 6]);
  });

  it('turns apostrophes into ’ and leaves what is not a quote', () => {
    expect(set("don't, l'eau, 'twas", 'en')).toBe('don’t, l’eau, ‘twas');
    expect(set("the dogs' bowls in the '90s", 'en')).toBe('the dogs’ bowls in the ’90s');
    expect(set('a 12 " board', 'en')).toBe('a 12 " board');
    expect(smartQuoteText('no quotes here', pairs('en'))).toBeUndefined();
  });

  it('resolves only when the quotes change, so other books hash as before', () => {
    expect(resolveAllConfig({ locale: 'de' }).typography).toBeUndefined();
    expect(resolveAllConfig({ locale: 'de', typography: { quotes: 'keep' } }).typography).toBeUndefined();
    expect(resolveAllConfig({ locale: 'de', typography: { quotes: 'auto' } }).typography?.quotes.primary).toEqual(['„', '“']);
    expect(resolveTypographyConfig({ quotes: 'auto' }, 'xx')).toBeUndefined();
    expect(resolveTypographyConfig({ quotes: { primary: ['»', '«'], secondary: ['›', '‹'], spaceInside: 'nbsp' } }, 'en')).toEqual({ quotes: { primary: ['»', '«'], secondary: ['›', '‹'], spaceInside: 'nbsp' } });
    expect(stripTypographyDefaults({ quotes: 'keep' })).toBeUndefined();
    expect(stripConfigDefaults({ typography: { quotes: 'keep' } }).typography).toBeUndefined();
    expect(stripConfigDefaults({ typography: { quotes: 'auto' } }).typography).toEqual({ quotes: 'auto' });
  });

  it('leaves inline code, maths and link addresses alone and keeps the source map in step', () => {
    const md = 'Use `say "hi"` and "quote" [it\'s](https://x.org/"a") $x"$ here.';
    const [block] = parseMarkdown(md, { quotes: pairs('de') });
    expect(block!.text).toContain('say "hi"');
    expect(block!.text).toContain('„quote“');
    expect(block!.text).toContain('it’s');
    expect(block!.sourceMap.length).toBe(block!.text.length);
    const at = block!.text.indexOf('„');
    expect(md[block!.sourceMap[at]!]).toBe('"');
    const plain = parseMarkdown(md)[0]!;
    expect(plain.text).toContain('"quote"');
  });

  it('maps a French pair and its spaces back to the source', () => {
    const md = 'Il dit "oui" ici.';
    const [block] = parseMarkdown(md, { quotes: pairs('fr') });
    expect(block!.text).toBe(`Il dit «${NNBSP}oui${NNBSP}» ici.`);
    expect(block!.sourceMap.map((o) => md[o])).toEqual(['I', 'l', ' ', 'd', 'i', 't', ' ', '"', '"', 'o', 'u', 'i', '"', '"', ' ', 'i', 'c', 'i', '.']);
  });

  it('sets the quotes of captions, notes and cells, their code left alone', () => {
    const q = pairs('pl');
    const spans = parseInlineSnippetSpans('Mapa "Polski" i `a="b"`', { quotes: q });
    expect(spans.map((s) => s.text).join('')).toBe('Mapa „Polski” i a="b"');
    const mapped = mapInlineSnippet('Mapa "Polski"', { quotes: q });
    expect(mapped.text).toBe('Mapa „Polski”');
    expect(mapped.sourceMap).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
  });

  it('prints the language\'s marks in the laid-out document', () => {
    const doc = buildDocument({ markdown: 'Er sagte "Hallo".' }, { locale: 'de', typography: { quotes: 'auto' }, bodyText: { hyphenation: { enabled: false } } });
    const text = doc.blocks.flatMap((b) => b.lines.map((l) => l.text)).join(' ');
    expect(text).toContain('„Hallo“');
    const kept = buildDocument({ markdown: 'Er sagte "Hallo".' }, { locale: 'de', bodyText: { hyphenation: { enabled: false } } });
    expect(kept.blocks.flatMap((b) => b.lines.map((l) => l.text)).join(' ')).toContain('"Hallo"');
  });
});
