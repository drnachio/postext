import { describe, expect, it } from 'vitest';
import {
  INGRAM_LISTING,
  KDP_LISTING,
  LULU_LISTING,
  lintListing,
  listingDescription,
  listingPreview,
  listingReading,
  type ListingIssue,
  type ListingReadingIssue,
  type ListingRules,
} from '../../production/index.js';

// The listing as the checks count it (#1799): `listingReading` beside
// `lintListing` on the same listing.

/** An issue of a reading without the places it adds. */
function plain(issue: ListingReadingIssue): ListingIssue {
  const copy: Record<string, unknown> = { ...issue };
  delete copy.index;
  delete copy.ofIndex;
  return copy as ListingIssue;
}

const listing = {
  title: 'The Lantern Keeper',
  author: 'Ada Lovelace',
  keywords: [
    'lighthouse mystery',
    'novela histórica de la guerra civil española aaaé',
    'Lighthouse mysteries',
    'lantern keeper',
    '#1 bestseller',
    'cozy crime',
    'lighthouse mystery',
    '灯台のミステリー',
  ],
  description: '<p>On an island with one road and one light, the keeper has gone missing.</p><h2>Praise</h2><p>Write to me@example.com.</p>',
};

describe('listingReading (#1799)', () => {
  it('gives each keyword its place, its bytes and characters, and the limits', () => {
    const reading = listingReading(listing, KDP_LISTING);
    expect(reading.platform).toBe('KDP');
    expect(reading.maxKeywords).toBe(7);
    expect(reading.keywords.map((k) => k.keyword)).toEqual(listing.keywords);
    expect(reading.keywords.map((k) => k.index)).toEqual([0, 1, 2, 3, 4, 5, 6, 7]);
    for (const k of reading.keywords) {
      expect(k.bytes, k.keyword).toBe(new TextEncoder().encode(k.keyword).length);
      expect(k.chars, k.keyword).toBe([...k.keyword].length);
      expect(k.maxBytes).toBe(50);
      expect('maxChars' in k).toBe(false);
    }
    // Two bytes to an accented letter, three to a Japanese character.
    expect(reading.keywords[1]).toMatchObject({ bytes: 52, chars: 49 });
    expect(reading.keywords[7]).toMatchObject({ bytes: 24, chars: 8 });
    expect(reading.keywordLine).toEqual({ chars: listing.keywords.reduce((n, k) => n + [...k].length, 0) + 7 });
  });

  it('counts the description and shows what stands before the fold', () => {
    const { description } = listingReading(listing, KDP_LISTING);
    expect(description.text).toBe(listingDescription(listing));
    expect(description.chars).toBe([...listing.description].length);
    expect(description.bytes).toBe(new TextEncoder().encode(listing.description).length);
    expect(description.charsNoSpaces).toBe([...listing.description.replace(/\s/g, '')].length);
    expect(description.maxChars).toBe(4000);
    expect('maxBytes' in description).toBe(false);
    expect('minChars' in description).toBe(false);
    expect(description.preview).toEqual(listingPreview(listing.description));
    expect(description.preview.text.startsWith('On an island')).toBe(true);
    const long = listingReading({ description: `<p>${'word '.repeat(80)}</p>` }, KDP_LISTING).description;
    expect(long.preview.cut).toBe(true);
    expect(long.preview).toEqual(listingPreview(`<p>${'word '.repeat(80)}</p>`));
  });

  it('has lintListing\'s issues in the same order, with the same counts', () => {
    const issues = lintListing(listing, KDP_LISTING);
    const reading = listingReading(listing, KDP_LISTING);
    expect(issues.map((i) => i.kind)).toEqual([
      'listingKeywordsTooMany',
      'listingKeywordTooLong',
      'listingKeywordRepeated',
      'listingKeywordInTitle',
      'listingKeywordBanned',
      'listingKeywordRepeated',
      'listingDescriptionTag',
      'listingDescriptionLink',
    ]);
    expect(reading.issues.map(plain)).toEqual(issues);
    // lintListing's own issues carry no place: they are what they were.
    for (const issue of issues) {
      expect('index' in issue, issue.kind).toBe(false);
      expect('ofIndex' in issue, issue.kind).toBe(false);
    }
    // The size an issue reports is the size the reading shows.
    const tooLong = reading.issues.find((i) => i.kind === 'listingKeywordTooLong');
    if (tooLong?.kind !== 'listingKeywordTooLong') throw new Error('no keyword over its size');
    expect(tooLong.bytes).toBe(reading.keywords[tooLong.index]!.bytes);
    expect(tooLong.max).toBe(reading.keywords[tooLong.index]!.maxBytes);
    expect(reading.issues.find((i) => i.kind === 'listingKeywordsTooMany')).toEqual({ kind: 'listingKeywordsTooMany', platform: 'KDP', count: reading.keywords.length, max: reading.maxKeywords });
  });

  it('tells a keyword written twice apart by its place', () => {
    const reading = listingReading(listing, KDP_LISTING);
    const about = reading.issues.filter((i): i is Extract<ListingReadingIssue, { keyword: string }> => 'keyword' in i);
    expect(about.map((i) => [i.kind, i.index])).toEqual([
      ['listingKeywordTooLong', 1],
      ['listingKeywordRepeated', 2],
      ['listingKeywordInTitle', 3],
      ['listingKeywordBanned', 4],
      ['listingKeywordRepeated', 6],
    ]);
    for (const issue of about) expect(reading.keywords[issue.index]!.keyword).toBe(issue.keyword);
    // "lighthouse mystery" stands at 0 and at 6: only the second is the
    // repeat, and both repeats name the first.
    const repeats = about.filter((i) => i.kind === 'listingKeywordRepeated');
    expect(repeats.map((i) => (i.kind === 'listingKeywordRepeated' ? [i.keyword, i.of, i.ofIndex] : []))).toEqual([
      ['Lighthouse mysteries', 'lighthouse mystery', 0],
      ['lighthouse mystery', 'lighthouse mystery', 0],
    ]);
    // An issue about the whole list or the description has no place.
    for (const issue of reading.issues) if (!('keyword' in issue)) expect('index' in issue, issue.kind).toBe(false);
  });

  it('agrees with lintListing on any listing and any rules', () => {
    const listings = [
      undefined,
      {},
      { keywords: 'one, two' },
      { keywords: 'one; one; ONES', description: 'See www.example.org for more' },
      { title: 'A', keywords: ['a', 'a'], description: `<p>${'a'.repeat(4100)}</p>` },
      listing,
    ];
    const sets: ListingRules[] = [KDP_LISTING, INGRAM_LISTING, LULU_LISTING, { platform: 'None' }, { platform: 'Tight', keywords: { max: 1, maxBytes: 2, maxChars: 2, maxLineChars: 3 }, description: { maxChars: 10, maxBytes: 10, minChars: 5000, tags: [] }, bannedTerms: ['one'] }];
    for (const metadata of listings) {
      for (const rules of sets) {
        const reading = listingReading(metadata, rules);
        expect(reading.issues.map(plain)).toEqual(lintListing(metadata, rules));
      }
    }
    expect(listingReading(undefined, KDP_LISTING)).toEqual({
      platform: 'KDP',
      keywords: [],
      maxKeywords: 7,
      keywordLine: { chars: 0 },
      description: { text: '', chars: 0, maxChars: 4000, bytes: 0, charsNoSpaces: 0, preview: { text: '', cut: false } },
      issues: [],
    });
  });
});

describe('IngramSpark\'s and Lulu\'s listing rules (#1799)', () => {
  it('checks IngramSpark\'s keyword line in characters and its description in bytes', () => {
    const keywords = Array.from({ length: 10 }, (_, i) => `${'k'.repeat(49)}${i}`);
    // Ten keywords of 50 characters and nine semicolons: 509.
    const reading = listingReading({ keywords }, INGRAM_LISTING);
    expect(reading.keywordLine).toEqual({ chars: 509, maxChars: 500 });
    expect(reading.issues).toEqual([{ kind: 'listingKeywordLineTooLong', platform: 'IngramSpark', chars: 509, max: 500 }]);
    expect(lintListing({ keywords: keywords.slice(0, 9) }, INGRAM_LISTING)).toEqual([]);
    expect('maxKeywords' in reading).toBe(false);
    // 3,993 letters in <p></p> are 4,000 bytes; one accent more is 4,002.
    const fits = `<p>${'a'.repeat(3993)}</p>`;
    expect(lintListing({ description: fits }, INGRAM_LISTING)).toEqual([]);
    const over = `<p>${'a'.repeat(3992)}é</p>`;
    expect([...over].length).toBe(4000);
    expect(lintListing({ description: over }, INGRAM_LISTING)).toEqual([{ kind: 'listingDescriptionTooManyBytes', platform: 'IngramSpark', bytes: 4001, max: 4000 }]);
    expect(listingReading({ description: over }, INGRAM_LISTING).description).toMatchObject({ chars: 4000, bytes: 4001, maxBytes: 4000 });
    // KDP counts the same text in characters, and takes it.
    expect(lintListing({ description: over }, KDP_LISTING)).toEqual([]);
    expect(lintListing({ description: '<h4>No</h4><p>Yes <b>and</b> <u>no</u></p>' }, INGRAM_LISTING).map((i) => (i.kind === 'listingDescriptionTag' ? i.tag : i.kind))).toEqual(['h4', 'u']);
  });

  it('checks Lulu\'s keywords in characters and its description without tags', () => {
    const fortyNine = `${'ñ'.repeat(48)}a`;
    expect(new TextEncoder().encode(fortyNine).length).toBe(97);
    expect(lintListing({ keywords: [fortyNine] }, LULU_LISTING)).toEqual([]);
    expect(listingReading({ keywords: [fortyNine, `${fortyNine}b`] }, LULU_LISTING).issues).toEqual([
      { kind: 'listingKeywordTooManyChars', platform: 'Lulu', keyword: `${fortyNine}b`, chars: 50, max: 49, index: 1 },
    ]);
    expect(listingReading({ keywords: [fortyNine] }, LULU_LISTING).keywords[0]).toEqual({ index: 0, keyword: fortyNine, bytes: 97, chars: 49, maxChars: 49 });
    const short = 'A short book about a lighthouse and its keeper, in two parts.';
    expect([...short.replace(/\s/g, '')].length).toBe(50);
    expect(lintListing({ description: short }, LULU_LISTING)).toEqual([]);
    expect(lintListing({ description: short.slice(0, -1) }, LULU_LISTING)).toEqual([{ kind: 'listingDescriptionTooShort', platform: 'Lulu', chars: 49, min: 50 }]);
    expect(listingReading({ description: short }, LULU_LISTING).description).toMatchObject({ charsNoSpaces: 50, minChars: 50 });
    // No description is no listing yet: nothing to count.
    expect(lintListing({}, LULU_LISTING)).toEqual([]);
    expect(lintListing({ description: `<p>${short}</p> <b>New</b>` }, LULU_LISTING)).toEqual([
      { kind: 'listingDescriptionTag', platform: 'Lulu', tag: 'p' },
      { kind: 'listingDescriptionTag', platform: 'Lulu', tag: 'b' },
    ]);
  });
});
