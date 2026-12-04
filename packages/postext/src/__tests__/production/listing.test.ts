import { describe, expect, it } from 'vitest';
import { buildCover, KDP_LISTING, lintListing, listingKeywords, listingPreview, listingText } from '../../production/index.js';
import type { PostextConfig } from '../../types/config.js';

describe('retail listing (#1777)', () => {
  it('reads keywords from a list or a line', () => {
    expect(listingKeywords({ keywords: ['a', ' b ', ''] })).toEqual(['a', 'b']);
    expect(listingKeywords({ keywords: 'one, two; three' })).toEqual(['one, two', 'three']);
    expect(listingKeywords({ keywords: 'one, two' })).toEqual(['one', 'two']);
    expect(listingKeywords({})).toEqual([]);
  });

  it('counts keywords in UTF-8 bytes, not letters', () => {
    // 48 letters, 2 of them accented: 50 bytes passes, one more does not.
    const fifty = 'novela histórica de la guerra civil española aaa';
    expect(new TextEncoder().encode(fifty).length).toBe(50);
    expect(lintListing({ keywords: [fifty] }, KDP_LISTING)).toEqual([]);
    expect(lintListing({ keywords: [`${fifty}é`] }, KDP_LISTING)).toEqual([
      { kind: 'listingKeywordTooLong', platform: 'KDP', keyword: `${fifty}é`, bytes: 52, max: 50 },
    ]);
  });

  it('reports too many keywords, repeats, title words and claims', () => {
    const issues = lintListing({
      title: 'The Lantern Keeper',
      author: 'Ada Lovelace',
      keywords: ['lighthouse mystery', 'Lighthouse mysteries', 'lantern keeper', '#1 bestseller', 'cozy crime', 'coastal fiction', 'island novel', 'picture book'],
    }, KDP_LISTING);
    expect(issues).toEqual([
      { kind: 'listingKeywordsTooMany', platform: 'KDP', count: 8, max: 7 },
      { kind: 'listingKeywordRepeated', keyword: 'Lighthouse mysteries', of: 'lighthouse mystery' },
      { kind: 'listingKeywordInTitle', keyword: 'lantern keeper' },
      { kind: 'listingKeywordBanned', platform: 'KDP', keyword: '#1 bestseller', term: 'bestseller' },
    ]);
  });

  it('matches a banned term whole', () => {
    expect(lintListing({ keywords: ['amazonian frogs'] }, KDP_LISTING)).toEqual([]);
    expect(lintListing({ keywords: ['amazon rainforest'] }, KDP_LISTING)[0]).toMatchObject({ kind: 'listingKeywordBanned', term: 'amazon' });
  });

  it('checks the description: length, tags and links', () => {
    const long = `<p>${'a'.repeat(3993)}</p>`;
    expect(lintListing({ description: long }, KDP_LISTING)).toEqual([]);
    expect(lintListing({ description: `${long}!` }, KDP_LISTING)).toEqual([{ kind: 'listingDescriptionTooLong', platform: 'KDP', chars: 4001, max: 4000 }]);
    expect(lintListing({ description: '<h2>Hi</h2><p>A <span>b</span> <span>c</span>. Write to me@example.com.</p>' }, KDP_LISTING)).toEqual([
      { kind: 'listingDescriptionTag', platform: 'KDP', tag: 'h2' },
      { kind: 'listingDescriptionTag', platform: 'KDP', tag: 'span' },
      { kind: 'listingDescriptionLink', text: 'me@example.com' },
    ]);
    expect(lintListing({ description: 'See www.example.org for more' }, KDP_LISTING)).toEqual([{ kind: 'listingDescriptionLink', text: 'www.example.org' }]);
  });

  it('shows the text before the fold', () => {
    expect(listingText('<p>Tom &amp; Jerry</p><p>&#233;t&eacute;</p>')).toBe('Tom & Jerry ét&eacute;');
    const words = Array.from({ length: 60 }, (_, i) => `word${i}`).join(' ');
    const preview = listingPreview(`<b>${words}</b>`);
    expect(preview.cut).toBe(true);
    expect(preview.text.endsWith('…')).toBe(true);
    expect([...preview.text].length).toBeLessThanOrEqual(221);
    expect(preview.text).not.toContain('<');
    expect(listingPreview('Short.')).toEqual({ text: 'Short.', cut: false });
  });

  it('reads tags in one pass, with no "<" left behind', () => {
    expect(listingText('<scr<script>ipt>alert(1)</b>')).toBe('ipt>alert(1)');
    expect(listingText('Keep 2 < 3 out <b')).toBe('Keep 2');
    expect(listingText('a<br/>b</li>c')).toBe('a b c');
    const hostile = `<A${'0'.repeat(50_000)}`;
    const start = performance.now();
    expect(lintListing({ description: hostile }, KDP_LISTING).map((i) => i.kind)).toEqual(['listingDescriptionTooLong']);
    expect(listingText(hostile)).toBe('');
    expect(performance.now() - start).toBeLessThan(500);
  });

  it('comes with the cover of a KDP version, once', () => {
    const config: PostextConfig = {
      page: { width: { value: 6, unit: 'in' }, height: { value: 9, unit: 'in' } },
      production: { versions: [{ id: 'kdp', name: 'KDP', binding: 'kdp-paperback-white' }, { id: 'pb', name: 'Paperback', binding: 'perfect' }] },
    };
    const metadata = { title: 'A', keywords: ['kindle unlimited romance'] };
    const kdp = buildCover({ config, version: 'kdp', pages: 200, metadata });
    expect(kdp.issues.filter((i) => i.kind.startsWith('listing'))).toEqual([
      { kind: 'listingKeywordBanned', platform: 'KDP', keyword: 'kindle unlimited romance', term: 'kindle unlimited' },
    ]);
    const own = buildCover({ config, version: 'pb', pages: 200, metadata });
    expect(own.issues.some((i) => i.kind.startsWith('listing'))).toBe(false);
  });
});
