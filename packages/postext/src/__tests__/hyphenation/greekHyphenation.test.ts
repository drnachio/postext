import { describe, it, expect } from 'vitest';
import { hyphenateByDictionary, matchHyphenationLocale, hyphenationLanguageLimits } from '../../hyphenation/hyphenate.js';
import { DOCUMENT_LANGUAGES as LANGUAGES, stringsFor } from '../../hyphenation/locale.js';
import { uppercasePreservingLength } from '../../pipeline/blocks/buildBlockKind.js';
import { uppercaseInLocale } from '../../pipeline/text/chips.js';
import { toCapitals } from '../../pipeline/text/greekCaps.js';
import { defaultResourceTypes } from '../../defaults/resources/resourceTypes.js';

const SHY = '­';
const divided = (word: string, locale = 'el'): string => hyphenateByDictionary(word, locale).split(SHY).join('-');

describe('Greek hyphenation (#1730)', () => {
  it('matches the Greek tags', () => {
    expect(matchHyphenationLocale('el')).toBe('el');
    expect(matchHyphenationLocale('el-GR')).toBe('el');
    expect(matchHyphenationLocale('el_CY')).toBe('el');
    expect(matchHyphenationLocale('el-polyton')).toBe('grc');
    expect(matchHyphenationLocale('grc')).toBe('grc');
  });

  it('divides by Greek syllables', () => {
    expect(divided('καλημέρα')).toBe('κα-λη-μέ-ρα');
    expect(divided('αυτοκίνητο')).toBe('αυ-το-κί-νη-το');
    expect(divided('Ελληνικά')).toBe('Ελ-λη-νι-κά');
    expect(divided('πρόγραμμα')).toBe('πρό-γραμ-μα');
  });

  it('keeps a digraph or diphthong whole and an initial cluster in the next syllable', () => {
    expect(divided('ευχαριστώ')).toBe('ευ-χα-ρι-στώ');
    expect(divided('πετρέλαιο')).toBe('πε-τρέ-λαιο');
    expect(divided('ουρανός')).toBe('ου-ρα-νός');
    expect(divided('εκστρατεία')).toBe('εκ-στρα-τεία');
  });

  it('reads the dialytika', () => {
    expect(divided('κοροϊδεύω')).toBe('κο-ροϊ-δεύω');
    expect(divided('λαϊκός')).toBe('λαϊ-κός');
  });

  it('leaves two letters at least on either side', () => {
    expect(hyphenationLanguageLimits('el')).toMatchObject({ leftMin: 2, rightMin: 2 });
    expect(divided('άστρο')).toBe('άστρο');
  });

  it('divides polytonic text with the polytonic patterns', () => {
    expect(divided('πολύτροπον', 'grc')).toBe('πο-λύ-τρο-πον');
    expect(divided('ἀνθρώπων', 'grc')).toBe('ἀν-θρώ-πων');
    // A polytonic quotation in a monotonic book.
    expect(divided('ἀνθρώπων', 'el')).toBe('ἀν-θρώ-πων');
    expect(hyphenateByDictionary('ἄνδρα μοι ἔννεπε καλημέρα', 'el').split(SHY).join('-')).toBe('ἄν-δρα μοι ἔν-νε-πε κα-λη-μέ-ρα');
  });

  it('lists Greek among the document languages', () => {
    expect(LANGUAGES.map((l) => l.tag)).toEqual(expect.arrayContaining(['el', 'grc']));
  });

  it('prints the Greek built-in words, for Ancient Greek too', () => {
    expect(defaultResourceTypes('el').find((t) => t.id === 'figure')?.captionPrefix).toBe('Εικόνα');
    expect(defaultResourceTypes('el-GR').find((t) => t.id === 'table')?.captionPrefix).toBe('Πίνακας');
    expect(stringsFor({ en: 'Figure', el: 'Εικόνα' }, 'grc')).toBe('Εικόνα');
  });
});

describe('Greek in capitals (#1730)', () => {
  it('drops the tonos and keeps the dialytika', () => {
    expect(uppercasePreservingLength('Καλημέρα')).toBe('ΚΑΛΗΜΕΡΑ');
    expect(uppercasePreservingLength('αϋπνία')).toBe('ΑΫΠΝΙΑ');
    expect(uppercasePreservingLength('διϊστάμενος')).toBe('ΔΙΪΣΤΑΜΕΝΟΣ');
  });

  it('keeps the length when a letter has tonos and dialytika', () => {
    const word = 'ΐ ΰ';
    const up = uppercasePreservingLength(word);
    expect(up).toBe('Ϊ Ϋ');
    expect(up.length).toBe(word.length);
  });

  it('drops the polytonic accents, breathings and iota subscript', () => {
    expect(uppercasePreservingLength('ἄνδρα μοι ἔννεπε, Μοῦσα')).toBe('ΑΝΔΡΑ ΜΟΙ ΕΝΝΕΠΕ, ΜΟΥΣΑ');
    expect(uppercasePreservingLength('τῷ')).toBe('ΤΩ');
  });

  it('applies in every case path, whatever the locale', () => {
    expect(uppercaseInLocale('Ελληνική τυπογραφία', 'en')).toBe('ΕΛΛΗΝΙΚΗ ΤΥΠΟΓΡΑΦΙΑ');
    expect(uppercaseInLocale('Ελληνική τυπογραφία', undefined)).toBe('ΕΛΛΗΝΙΚΗ ΤΥΠΟΓΡΑΦΙΑ');
    expect(toCapitals('Κεφάλαιο 3 · Straße')).toBe('ΚΕΦΑΛΑΙΟ 3 · STRASSE');
  });

  it('leaves Latin text as before', () => {
    expect(uppercasePreservingLength('Café Straße')).toBe('CAFÉ STRAßE');
  });
});

describe('Greek citation locators (#1730)', () => {
  it('reads σ., σσ. and κεφ.', async () => {
    const { parseLocator } = await import('../../parse/citations.js');
    expect(parseLocator(', σ. 33')).toMatchObject({ locator: '33', label: 'page' });
    expect(parseLocator(', σσ. 12–14')).toMatchObject({ locator: '12–14', label: 'page' });
    expect(parseLocator(', κεφ. 3')).toMatchObject({ locator: '3', label: 'chapter' });
  });
});
