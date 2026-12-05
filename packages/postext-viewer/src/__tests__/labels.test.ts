import { describe, expect, it } from 'vitest';
import type { VDTPage } from 'postext';
import { cutOf, DEFAULT_LABELS, dressChanges, labelsOf, pageName, readDress } from '../labels.js';
import { viewerStyles } from '../styles.js';

// #1798: a page's name and what its element carries.

const page = (over: Partial<VDTPage> = {}) => ({ index: 3, pageLabel: 'iv', ...over }) as VDTPage;

describe('pageName', () => {
  it('fills the place, the count and the printed label', () => {
    expect(pageName(DEFAULT_LABELS.page, page(), 3, 30)).toBe('Page 4 of 30');
    expect(pageName('Page {label} ({n}/{count})', page(), 3, 30)).toBe('Page iv (4/30)');
  });

  it('asks a function of the page', () => {
    const labels = labelsOf({ page: (p, i, count) => `${p.pageLabel}, sheet ${i + 1} of ${count}` });
    expect(pageName(labels.page, page(), 3, 30)).toBe('iv, sheet 4 of 30');
  });
});

describe('cutOf', () => {
  const path = [{ op: 'M' as const, x: 0, y: 0 }, { op: 'Z' as const }];

  it('says what a die takes from the page', () => {
    expect(cutOf(page())).toBeNull();
    expect(cutOf(page({ dieCut: { holes: [], sources: [], wrapGapPx: [] } }))).toBeNull();
    expect(cutOf(page({ dieCut: { holes: [path], sources: ['window'], wrapGapPx: [0] } }))).toBe('holes');
    expect(cutOf(page({ dieCut: { holes: [], outline: [path], sources: [], wrapGapPx: [] } }))).toBe('outline');
    expect(cutOf(page({ dieCut: { holes: [path], outline: [path], sources: ['window'], wrapGapPx: [0] } }))).toBe('holes outline');
  });
});

describe('page attributes', () => {
  it('reads attributes and classes, and leaves the viewer\'s own alone', () => {
    const dress = readDress({ 'data-kind': 'cover', 'aria-current': true, tabindex: 0, hidden: false, title: null, lang: undefined, class: 'cover  pv-page left cover', role: 'button', 'aria-label': 'x', 'data-page': 9, 'DATA-CUT': 'no', style: 'color:red' });
    expect([...dress.attributes]).toEqual([['data-kind', 'cover'], ['aria-current', ''], ['tabindex', '0']]);
    expect(dress.classes).toEqual(['cover', 'left']);
    expect(readDress(null)).toEqual({ attributes: new Map(), classes: [] });
    expect(readDress(undefined).classes).toEqual([]);
  });

  it('writes only what differs from what the element has', () => {
    const held = readDress({ 'data-kind': 'cover', 'data-part': '1', class: 'cover left' });
    expect(dressChanges(held, held)).toEqual({ set: [], remove: [], addClasses: [], removeClasses: [] });
    const next = readDress({ 'data-kind': 'body', 'data-edge': 'right', 'data-side': 'left', class: 'left wide' });
    expect(dressChanges(held, next)).toEqual({ set: [['data-kind', 'body'], ['data-edge', 'right']], remove: ['data-part'], addClasses: ['wide'], removeClasses: ['cover'] });
    expect(dressChanges(next, readDress(undefined))).toEqual({ set: [], remove: ['data-kind', 'data-edge'], addClasses: [], removeClasses: ['left', 'wide'] });
  });
});

describe('viewerStyles', () => {
  it('is the stylesheet a host may load itself', () => {
    expect(viewerStyles.startsWith('.postext-viewer{')).toBe(true);
    expect(viewerStyles.endsWith('}\n')).toBe(true);
    // A cut page has no box of its own behind it.
    expect(viewerStyles).toContain('.postext-viewer .pv-page[data-cut]{background:none}');
    expect(viewerStyles).toContain('.postext-viewer .pv-page[data-cut~=outline]{box-shadow:none}');
  });
});
