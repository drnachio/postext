import { describe, expect, it } from 'vitest';
import { KDP_DELIVERY_RATES, KDP_MARKETPLACES } from 'postext';
import { MARKETPLACE_OPTIONS, parseListPrices } from './EpubGenerationSection.js';

describe('EPUB settings section (#1882)', () => {
  it('reads list prices typed with commas, spaces or currency signs', () => {
    expect(parseListPrices('2.99, 4.99 $9.99;0;abc')).toEqual([2.99, 4.99, 9.99]);
    expect(parseListPrices('')).toEqual([]);
  });

  it('names every store with its currency', () => {
    expect(MARKETPLACE_OPTIONS).toEqual(KDP_MARKETPLACES.map((m) => ({ value: m, label: `amazon.${m} (${KDP_DELIVERY_RATES[m].currency})` })));
  });
});
