import { afterEach, describe, expect, it } from 'vitest';
import { deflateSync, inflateSync } from '../../util/compress.js';
import { LiangHyphenator, useWasmHyphenator } from '../../hyphenation/liang.js';
import { PATTERNS } from '../../hyphenation/patterns/index.js';
import {
  HYPHENATION_LOCALES,
  hyphenateByDictionary,
  hyphenationLanguageLimits,
  setHyphenationLimits,
} from '../../hyphenation/hyphenate.js';
import { readyWasmInstance } from '../../knuthPlass/wasm/engine.js';
import type { HyphenationLocale } from '../../types.js';

const LOCALE_SAMPLES: Partial<Record<HyphenationLocale, readonly string[]>> = {
  'en-us': ['hyphenation', 'internationalization', 'extraordinary', "arm's", "person's", "mother's", 'input/output', 'to\u00ADgether'],
  'en-gb': ['hyphenation', 'internationalisation', 'characterisation', "person's"],
  'es': ['extraordinariamente', 'internacionalización', 'constitucionalismo', 'entrada/salida'],
  'fr': ['anticonstitutionnellement', 'développement', "aujourd'hui", "aujourd’hui", "jusqu’à"],
  'de': ['Donaudampfschifffahrtsgesellschaft', 'Verantwortungsbewusstsein', 'Selbstverständlichkeit'],
  'it': ['precipitevolissimevolmente', "dell’acqua", "quest’anno", 'straordinario'],
  'pt': ['inconstitucionalissimamente', 'desenvolvimento', 'responsabilidade'],
  'ca': ['nosaltres', 'Nosaltres', 'vosaltres', 'benestar', 'desigualtat', 'il·lusió', 'paral·lel', 'ciència', "l'alba", "s'havia"],
  'nl': ['aansprakelijkheidswaardevaststellingsveranderingen', 'verantwoordelijkheid'],
  'el': ['ευχαριστώ', 'πετρέλαιο', 'πανεπιστήμιο', 'δημοκρατία', 'φιλοσοφία'],
  'grc': ['ἄνθρωπος', 'φιλοσοφία', 'ἐλευθερία', 'δημοκρατία', 'στρατηγός'],
  'ru': ['программирование', 'достопримечательность', 'за́мок', 'замо́к', 'инкогнито'],
  'uk': ['програмування', 'об’єкт', 'відповідальність'],
  'be': ['праграмаванне', 'сям’я', 'адказнасць'],
  'bg': ['програмиране', 'отговорност', 'конституция'],
  'sr': ['програмирање', 'одговорност', 'интернационализација'],
  'mk': ['програмирање', 'сестра', 'јаблако', 'одговорност'],
  'kk': ['бағдарламалау', 'мектеп', 'ұлттық', 'таулар'],
  'ky': ['программалоо', 'таалим', 'компьютер', 'оору'],
  'tt': ['программалаштыру', 'компьютер', 'җаваплылык'],
  'ba': ['программалау', 'яуаплылыҡ', 'республика'],
  'tg': ['барномасозӣ', 'масъулият', 'ҷумҳурӣ'],
  'mn': ['програмчлал', 'хариуцлага', 'боловсрол'],
  'pl': ['międzynarodowy', 'odpowiedzialność', 'konstytucja'],
  'sk': ['medzinárodný', 'zodpovednosť', 'predĺženie'],
  'sv': ['internationalisering', 'ansvarsfullhet', 'sammanfattning'],
  'da': ['internationalisering', 'ansvarlighed', 'forbindelse'],
  'nb': ['internasjonalisering', 'attende', 'betre', 'ansvarlighet'],
  'nn': ['internasjonalisering', 'attende', 'betre', 'ansvarleg'],
  'fi': ['kansainvälistyminen', 'vastuullisuus', 'järjestelmä'],
  'is': ['alþjóðavæðing', 'ábyrgð', 'samfélagsþróun'],
  'et': ['rahvusvahelistumine', 'vastutus', 'ettevõtlus'],
  'lt': ['tarptautiškumas', 'atsakomybė', 'konstitucija'],
  'hr': ['međunarodni', 'odgovornost', 'konstitucija'],
  'sl': ['mednarodni', 'odgovornost', 'ustavnost'],
  'sr-latn': ['programiranje', 'odgovornost', 'internacionalizacija'],
  'tr': ['İSTANBUL', 'IŞIK', 'Türkiye', 'uluslararasılaştırma', 'sorumluluk'],
  'cy': ['rhyngwladol', 'cyfrifoldeb', 'cymdeithas', 'gŵyl', 'tŷ'],
  'ga': ['idirnáisiúnta', 'freagracht', 'comhphobal'],
  'eu': ['nazioartekotzea', 'erantzukizuna', 'konstituzioa'],
  'gl': ['internacionalización', 'responsabilidade', 'extraordinario'],
  'af': ['internasionalisering', 'verantwoordelikheid', 'samewerking'],
  'la': ['extraordinarius', 'philosophia', 'respublica'],
  'hi': ['अन्तर्राष्ट्रीय', 'विश्वविद्यालय', 'संविधान'],
  'mr': ['आंतरराष्ट्रीय', 'विद्यापीठ', 'जबाबदारी'],
  'bn': ['আন্তর্জাতিক', 'বিশ্ববিদ্যালয়', 'দায়িত্বশীলতা'],
  'as': ['আন্তর্জাতিক', 'বিশ্ববিদ্যালয়', 'দায়বদ্ধতা'],
  'pa': ['ਅੰਤਰਰਾਸ਼ਟਰੀ', 'ਯੂਨੀਵਰਸਿਟੀ', 'ਜ਼ਿੰਮੇਵਾਰੀ'],
  'gu': ['આંતરરાષ્ટ્રીય', 'વિશ્વવિદ્યાલય', 'જવાબદારી'],
  'or': ['ଆନ୍ତର୍ଜାତୀୟ', 'ବିଶ୍ୱବିଦ୍ୟାଳୟ', 'ଦାୟିତ୍ୱ'],
  'ta': ['பன்னாட்டு', 'பல்கலைக்கழகம்', 'பொறுப்புணர்வு'],
  'te': ['అంతర్జాతీయ', 'విశ్వవిద్యాలయం', 'బాధ్యత'],
  'kn': ['ಅಂತಾರಾಷ್ಟ್ರೀಯ', 'ವಿಶ್ವವಿದ್ಯಾಲಯ', 'ಜವಾಬ್ದಾರಿ'],
  'ml': ['അന്താരാഷ്ട്ര', 'സർവ്വകലാശാല', 'ഉത്തരവാദിത്തം'],
};

const EDGE_CASES = [
  '',
  'a',
  'ab',
  'abc',
  'abcd',
  'abcde',
  'input/output',
  'and/or',
  '/leading',
  'trailing/',
  'a / b',
  'to\u00ADgether',
  '\u00ADAlice',
  'Hyphenation',
  'HYPHENATION',
  'constructor',
  'toString',
  '__proto__',
];

afterEach(() => {
  useWasmHyphenator(true);
  setHyphenationLimits(undefined);
  delete (globalThis as { __postextHyphenTap?: unknown }).__postextHyphenTap;
});

describe('LiangHyphenator WASM ↔ TypeScript parity (#2190)', () => {
  it('shares one single WebAssembly.Instance with the line breaker', () => {
    const a = readyWasmInstance();
    const b = readyWasmInstance();
    expect(a).not.toBeNull();
    expect(a).toBe(b);
  });

  it('produces identical results in Rust/WASM and TS fallback across all bundled locales', () => {
    for (const locale of HYPHENATION_LOCALES) {
      const lang = PATTERNS[locale];
      const hyphenator = new LiangHyphenator(lang);
      const words = [...(LOCALE_SAMPLES[locale] ?? []), ...EDGE_CASES];

      for (const word of words) {
        useWasmHyphenator(true);
        const wasmParts = hyphenator.hyphenate(word);
        const wasmText = hyphenator.hyphenateText(word);

        useWasmHyphenator(false);
        const tsParts = hyphenator.hyphenate(word);
        const tsText = hyphenator.hyphenateText(word);

        expect(wasmParts, `${locale} hyphenate(${JSON.stringify(word)})`).toEqual(tsParts);
        expect(wasmText, `${locale} hyphenateText(${JSON.stringify(word)})`).toBe(tsText);
      }

      // Also verify full pipeline (`hyphenateByDictionary`) with Catalan, Cyrillic,
      // apostrophe, Turkish and Indic post-processing in both backends.
      const phrase = (LOCALE_SAMPLES[locale] ?? ['hyphenation']).join(' ');
      setHyphenationLimits({ leftMin: lang.leftmin, rightMin: lang.rightmin });
      useWasmHyphenator(true);
      const wasmDict = hyphenateByDictionary(phrase, locale);
      // Use a distinct LimitSet id to bypass the word memo between backends.
      setHyphenationLimits({ leftMin: lang.leftmin, rightMin: lang.rightmin, minWordLength: 4 });
      useWasmHyphenator(false);
      const tsDict = hyphenateByDictionary(phrase, locale);
      setHyphenationLimits({ leftMin: lang.leftmin, rightMin: lang.rightmin, minWordLength: 4 });
      useWasmHyphenator(true);
      const wasmDict4 = hyphenateByDictionary(phrase, locale);

      expect(wasmDict4, `${locale} hyphenateByDictionary`).toBe(tsDict);
      expect(wasmDict.replaceAll('\u00AD', '').replaceAll('\u200B', '')).toBe(phrase.replaceAll('\u00AD', ''));
    }
  });

  it('handles exceptions, soft hyphens, slash joints, limits, and last-wins duplicates identically', () => {
    const custom = new LiangHyphenator({
      leftmin: 2,
      rightmin: 2,
      patterns: {
        3: 'а1аа4аa1bb1c',
        4: 'ab1cd',
      },
      exceptions: 'nos‧al‧tres, You‧Tube',
    });

    for (const mode of [true, false]) {
      useWasmHyphenator(mode);
      expect(custom.hyphenate('nosaltres')).toEqual(['nos', 'al', 'tres']);
      expect(custom.hyphenate('Nosaltres')).toEqual(['Nos', 'al', 'tres']);
      expect(custom.hyphenate('YOUTUBE')).toEqual(['YOU', 'TUBE']);
      expect(custom.hyphenate('to\u00ADgether')).toEqual(['to\u00ADgether']);
      // Last-wins: а4а overwrites а1а so no break inside аа.
      expect(custom.hyphenate('таалим')).toEqual(['таалим']);
      // Slash joints: U+200B after internal slash, not at edges or beside whitespace.
      expect(custom.hyphenateText('input/output')).toBe('input/\u200Boutput');
      expect(custom.hyphenateText('/leading')).toBe('/leading');
      expect(custom.hyphenateText('trailing/')).toBe('trailing/');
      expect(custom.hyphenateText('a / b')).toBe('a / b');
    }
  });

  it('reports language limits synchronously without inflating dictionaries', () => {
    expect(hyphenationLanguageLimits('en-us')).toEqual({ leftMin: 2, rightMin: 3, minWordLength: 5 });
    expect(hyphenationLanguageLimits('ca')).toEqual({ leftMin: 2, rightMin: 2, minWordLength: 4 });
    expect(hyphenationLanguageLimits('pt')).toEqual({ leftMin: 2, rightMin: 4, minWordLength: 5 });
  });

  it('invokes __postextHyphenTap once per outermost call without double-counting', () => {
    const calls: number[] = [];
    (globalThis as { __postextHyphenTap?: (ms: number) => void }).__postextHyphenTap = (ms) => calls.push(ms);
    const h = new LiangHyphenator(PATTERNS['en-us']);
    h.hyphenate('hyphenation');
    h.hyphenateText('hyphenation internationalization extraordinary');
    expect(calls.length).toBe(2);
    expect(calls.every((ms) => ms >= 0)).toBe(true);
  });

  it('front-coded streaming decode matches plain newline-separated decode in WASM and TS (#2361)', () => {
    const decoder = new TextDecoder('utf-8', { fatal: true });
    const decodeFrontCoded = (b64: string): string => {
      const bin = atob(b64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
      const raw = inflateSync(bytes);
      expect(raw[0]).toBe(0);
      const text = decoder.decode(raw);
      const out: string[] = [];
      const cur: number[] = [];
      let hasRecord = false;
      for (let i = 0; i < text.length; i++) {
        const code = text.charCodeAt(i);
        if (code < 0x20) {
          if (hasRecord) out.push(String.fromCharCode(...cur));
          cur.length = Math.min(code, cur.length);
          hasRecord = true;
        } else {
          cur.push(code);
        }
      }
      if (hasRecord) out.push(String.fromCharCode(...cur));
      return out.join('\n');
    };

    // Every bundled compressed dictionary uses the front-coded format (leading 0x00).
    for (const locale of HYPHENATION_LOCALES) {
      const lang = PATTERNS[locale];
      if (!lang.compressed) continue;
      const plainText = decodeFrontCoded(lang.compressed);
      expect(plainText.length, `${locale} decoded patterns`).toBeGreaterThan(0);
    }

    // Compare front-coded compressed vs plain newline-separated across diverse scripts in both backends.
    const locales: readonly HyphenationLocale[] = ['en-us', 'es', 'de', 'fr', 'ru', 'el', 'grc', 'pl', 'nb', 'hi', 'ml'];
    for (const locale of locales) {
      const lang = PATTERNS[locale];
      const plainText = decodeFrontCoded(lang.compressed!);
      const fromFrontCoded = new LiangHyphenator(lang);
      const fromPlain = new LiangHyphenator({
        leftmin: lang.leftmin,
        rightmin: lang.rightmin,
        build: () => plainText,
        exceptions: lang.exceptions,
      });
      const words = [...(LOCALE_SAMPLES[locale] ?? []), ...EDGE_CASES];
      for (const wasm of [true, false]) {
        useWasmHyphenator(wasm);
        for (const word of words) {
          expect(fromFrontCoded.hyphenate(word), `${locale} wasm=${wasm} ${word}`).toEqual(fromPlain.hyphenate(word));
        }
      }
    }

    // Synthetic front-coded stream with shared digit prefixes and >31-unit patterns.
    const rawPatterns = [
      '_hy3ph',
      'hy1p',
      'he2n',
      '3na',
      '1ti',
      '2on_',
      '1a2bcdefghijklmnopqrstuvwxyz1234567890',
      '1a2bcdefghijklmnopqrstuvwxyz1234567891',
    ];
    const sorted = [...rawPatterns].sort();
    let prev = '';
    const fc = sorted.map((s) => {
      let k = 0;
      const lim = Math.min(prev.length, s.length, 31);
      while (k < lim && prev.charCodeAt(k) === s.charCodeAt(k)) k++;
      prev = s;
      return String.fromCharCode(k) + s.slice(k);
    }).join('');
    const deflated = deflateSync(new TextEncoder().encode(fc), { level: 9 });
    let bin = '';
    for (let i = 0; i < deflated.length; i++) bin += String.fromCharCode(deflated[i]!);
    const fcHyph = new LiangHyphenator({ leftmin: 2, rightmin: 2, compressed: btoa(bin) });
    const plainHyph = new LiangHyphenator({ leftmin: 2, rightmin: 2, build: () => rawPatterns.join('\n') });
    for (const wasm of [true, false]) {
      useWasmHyphenator(wasm);
      expect(fcHyph.hyphenate('hyphenation')).toEqual(plainHyph.hyphenate('hyphenation'));
    }
  });
});
