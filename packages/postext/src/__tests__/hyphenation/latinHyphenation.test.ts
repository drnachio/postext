import { describe, it, expect } from 'vitest';
import { hyphenateByDictionary, matchHyphenationLocale, hyphenationLanguageLimits, HYPHENATION_LOCALES } from '../../hyphenation/hyphenate.js';
import { DOCUMENT_LANGUAGES, hyphenationFallbackOf, hyphenationLocaleFor, stringsKeyOf } from '../../hyphenation/locale.js';
import { buildDocument } from '../../pipeline/index.js';
import { formatWarning } from '../../pipeline/contentWarnings.js';
import { installSizedStub } from '../vertical/stub.js';

installSizedStub();

const SHY = String.fromCharCode(0xad);
const divided = (word: string, locale: string): string => hyphenateByDictionary(word, locale).split(SHY).join('-');
const check = (locale: string, words: string[]) => {
  for (const w of words) expect(divided(w.replaceAll('-', ''), locale), `${locale} ${w}`).toBe(w);
};

describe('Latin-script hyphenation (#1965)', () => {
  it('matches the tags of the new languages, by script and region where they decide', () => {
    for (const tag of ['pl', 'sk', 'sv', 'da', 'nb', 'nn', 'fi', 'is', 'et', 'lt', 'hr', 'sl', 'tr', 'cy', 'ga', 'eu', 'gl', 'af', 'la'] as const) {
      expect(matchHyphenationLocale(tag)).toBe(tag);
      expect(HYPHENATION_LOCALES).toContain(tag);
    }
    expect(matchHyphenationLocale('pl-PL')).toBe('pl');
    expect(matchHyphenationLocale('en-GB')).toBe('en-gb');
    expect(matchHyphenationLocale('en_gb')).toBe('en-gb');
    expect(matchHyphenationLocale('en-AU')).toBe('en-us');
    expect(matchHyphenationLocale('en')).toBe('en-us');
    expect(matchHyphenationLocale('no')).toBe('nb');
    expect(matchHyphenationLocale('sr-Latn')).toBe('sr-latn');
    expect(matchHyphenationLocale('sr-Latn-RS')).toBe('sr-latn');
    expect(matchHyphenationLocale('bs')).toBe('sr-latn');
    expect(matchHyphenationLocale('sr')).toBe('sr');
    expect(matchHyphenationLocale('kk-Latn')).toBeUndefined();
  });

  it('ships no patterns for Czech, Hungarian, Latvian and Romanian (their licences), and reports the fallback', () => {
    for (const tag of ['cs', 'hu', 'lv', 'ro']) {
      expect(matchHyphenationLocale(tag), tag).toBeUndefined();
      expect(hyphenationLocaleFor(tag)).toBe('en-us');
      expect(hyphenationFallbackOf(tag)).toEqual({ asked: tag, used: 'en-us' });
      expect(DOCUMENT_LANGUAGES.map((l) => l.tag)).toContain(tag);
    }
    expect(hyphenationFallbackOf('pl')).toBeUndefined();
    expect(hyphenationFallbackOf('ja')).toBeUndefined();
    expect(hyphenationFallbackOf('ar')).toBeUndefined();
    expect(hyphenationFallbackOf('')).toBeUndefined();
  });

  it('takes the least letters of each language from its file', () => {
    expect(hyphenationLanguageLimits('pl')).toMatchObject({ leftMin: 2, rightMin: 2 });
    expect(hyphenationLanguageLimits('sk')).toMatchObject({ leftMin: 2, rightMin: 3 });
    expect(hyphenationLanguageLimits('et')).toMatchObject({ leftMin: 2, rightMin: 3 });
    expect(hyphenationLanguageLimits('cy')).toMatchObject({ leftMin: 2, rightMin: 3 });
    expect(hyphenationLanguageLimits('ga')).toMatchObject({ leftMin: 2, rightMin: 3 });
    expect(hyphenationLanguageLimits('af')).toMatchObject({ leftMin: 1, rightMin: 2 });
    expect(hyphenationLanguageLimits('en-gb')).toMatchObject({ leftMin: 2, rightMin: 3 });
  });

  it('divides words of each language', () => {
    check('pl', ['przy-ja-ciel', 'książ-ka', 'naj-przy-jem-niej-szy', 'rze-czy-wi-stość', 'War-sza-wa']);
    check('sk', ['po-čí-tač', 'vĺč-ko-via']);
    check('sv', ['till-sam-mans', 'män-ni-skor', 'bok-stavs-ord-ning']);
    check('da', ['bog-sta-ver', 'for-fat-te-ren', 'kø-ben-havn-ske']);
    check('nb', ['bok-sta-ver', 'for-fat-te-ren', 'data-ma-skin']);
    check('nn', ['bok-sta-var', 'for-fat-ta-ren']);
    check('fi', ['kir-joit-ta-mi-nen', 'tie-to-ko-ne', 'suo-ma-lai-nen']);
    check('is', ['þjóð-fé-lag-ið', 'bók-mennt-ir', 'Reykja-vík']);
    check('et', ['raa-ma-tu-kogu', 'kir-ju-ta-mine']);
    check('lt', ['uni-ver-si-te-tas', 'lie-tu-viš-kas']);
    check('hr', ['knjiž-ni-ca', 'ra-ču-na-lo']);
    check('sl', ['knji-žni-ca', 'ra-ču-nal-nik']);
    check('sr-Latn', ['bi-bli-o-te-ka', 'uni-ver-zi-tet', 'či-ta-nje']);
    check('tr', ['ki-tap-lık', 'bil-gi-sa-yar', 'İs-tan-bul']);
    check('cy', ['llyfr-gell', 'cyf-rif-iadur', 'ŵyr-ion']);
    check('ga', ['leabh-ar-lann', 'oll-scoil']);
    check('eu', ['li-bu-ru-te-gia', 'or-de-na-gai-lua']);
    check('gl', ['bi-blio-te-ca', 'uni-ver-si-da-de']);
    check('af', ['bi-bli-o-teek', 're-ke-naar']);
    check('la', ['bi-blio-the-ca', 'uni-ver-si-tas']);
    check('en-GB', ['col-our', 'type-set-ting', 'pro-gramme']);
  });

  it('keeps a letter hypher does not know inside its word', () => {
    // þ and ð divide nothing on their own: the run is the whole word.
    expect(hyphenateByDictionary('þjóðfélagið', 'is')).not.toMatch(/^þ\u{AD}/u);
    expect(divided('dóttir/sonur', 'is')).toBe(`dótt-ir/${String.fromCharCode(0x200b)}son-ur`);
  });

  it('reads Serbian in Latin letters and Norwegian with their own strings key', () => {
    expect(stringsKeyOf('sr-Latn')).toBe('sr-latn');
    expect(stringsKeyOf('sr')).toBe('sr');
    expect(stringsKeyOf('no')).toBe('nb');
  });

  it('reports a language without patterns once per language, while hyphenation is on', () => {
    const doc = buildDocument({ markdown: 'Dobrý den.\n\nNa shledanou.' }, { locale: 'cs' });
    const warnings = (doc.contentWarnings ?? []).filter((w) => w.kind === 'hyphenationFallback');
    expect(warnings).toEqual([{ kind: 'hyphenationFallback', locale: 'cs', used: 'en-us' }]);
    expect(formatWarning(warnings[0]!)).toContain('"cs"');
    const off = buildDocument({ markdown: 'Dobrý den.' }, { locale: 'cs', bodyText: { hyphenation: { enabled: false } } });
    expect((off.contentWarnings ?? []).some((w) => w.kind === 'hyphenationFallback')).toBe(false);
    const pl = buildDocument({ markdown: 'Dzień dobry.' }, { locale: 'pl' });
    expect((pl.contentWarnings ?? []).some((w) => w.kind === 'hyphenationFallback')).toBe(false);
  });
});
