import { describe, expect, it } from 'vitest';
import { layoutTrack, openingPlaces, pageByRow, pageMostInView, pagesInView, pageToTrack, positionAt, resolveZoom, revealAlong, scrollFor, scrollOfPosition, shownSizes, trackToPage } from '../layout.js';

const sizes = [{ width: 600, height: 800 }, { width: 600, height: 800 }, { width: 400, height: 800 }];

describe('track layout', () => {
  it('fits the widest page across, less the gap each side', () => {
    expect(resolveZoom('fit-width', sizes, 1232, 900, 16)).toBeCloseTo(2);
    expect(resolveZoom('fit-page', sizes, 1232, 832, 16)).toBeCloseTo(1);
    expect(resolveZoom(20, sizes, 1232, 900, 16)).toBe(8);
    expect(resolveZoom(0.01, sizes, 1232, 900, 16, 0.25)).toBe(0.25);
  });

  it('stacks pages with the gap, centred across', () => {
    const t = layoutTrack(sizes, 1, 16, 1000);
    expect(t.boxes.map((b) => b.top)).toEqual([16, 832, 1648]);
    expect(t.boxes[0]!.left).toBe(200);
    expect(t.boxes[2]!.left).toBe(300);
    expect(t.height).toBe(2464);
    // A track wider than the view when the pages are.
    expect(layoutTrack(sizes, 2, 16, 1000).width).toBe(1232);
  });

  it('trims the shown size by the inset each side', () => {
    expect(shownSizes([{ width: 620, height: 820 }], 10)).toEqual([{ width: 600, height: 800 }]);
  });

  it('finds the pages in view, the overscan and the one most in view', () => {
    const { boxes } = layoutTrack(sizes, 1, 16, 1000);
    expect(pagesInView(boxes, 700, 400)).toEqual([0, 1]);
    expect(pagesInView(boxes, 700, 400, 1)).toEqual([0, 2]);
    expect(pagesInView(boxes, 10_000, 400)).toBeNull();
    expect(pageMostInView(boxes, 700, 400)).toBe(1);
    expect(pageMostInView(boxes, 0, 400)).toBe(0);
  });

  it('turns track points into sheet points and back, trim included', () => {
    const { boxes } = layoutTrack(sizes, 2, 16, 1400);
    const at = trackToPage(boxes, 2, 10, boxes[1]!.left + 100, boxes[1]!.top + 50)!;
    expect(at).toEqual({ pageIndex: 1, x: 60, y: 35 });
    expect(pageToTrack(boxes, 2, 10, 1, at.x, at.y)).toEqual({ x: boxes[1]!.left + 100, y: boxes[1]!.top + 50 });
    expect(trackToPage(boxes, 2, 0, 1, 1)).toBeNull();
  });

  it('scrolls a point to a third of the view, within the track', () => {
    expect(scrollFor(1000, 600, 5000)).toBe(800);
    expect(scrollFor(50, 600, 5000)).toBe(0);
    expect(scrollFor(4900, 600, 5000)).toBe(4400);
  });
});

// #1798: where a place is brought into view, and the scroll as a page and
// a fraction of it.
describe('revealAlong', () => {
  // A view 400 long over a track 2000 long, scrolled to 600: it shows 600–1000.
  const along = (align: 'nearest' | 'start' | 'center', from: number, to: number, scroll = 600) => revealAlong(align, scroll, 400, from, to, 2000, 24);

  it('does nothing for a place in view when asked for the nearest', () => {
    expect(along('nearest', 700, 720)).toBe(600);
    expect(along('nearest', 624, 976)).toBe(600);
  });

  it('scrolls by the least that shows a place out of view, with a margin', () => {
    expect(along('nearest', 500, 520)).toBe(476);
    expect(along('nearest', 1100, 1120)).toBe(744);
    // Within the margin of an edge counts as out of view.
    expect(along('nearest', 610, 630)).toBe(586);
  });

  it('shows the start of a place longer than the view', () => {
    expect(along('nearest', 650, 1200)).toBe(650);
  });

  it('puts the place at the start or in the middle', () => {
    expect(along('start', 700, 720)).toBe(676);
    expect(along('center', 700, 720)).toBe(510);
  });

  it('stays within the track', () => {
    expect(along('start', 10, 30)).toBe(0);
    expect(along('center', 1990, 2000)).toBe(1600);
    // A track shorter than the view does not scroll.
    expect(revealAlong('center', 0, 400, 100, 120, 300, 24)).toBe(0);
  });
});

describe('scroll position', () => {
  const at = (zoom: number) => layoutTrack([{ width: 600, height: 800 }, { width: 600, height: 400 }, { width: 600, height: 800 }], zoom, 16, 1000).boxes;

  it('names the page the top of the view is on and how far down it', () => {
    const boxes = at(1);
    expect(positionAt(boxes, 16)).toEqual({ pageIndex: 0, fraction: 0 });
    expect(positionAt(boxes, 416)).toEqual({ pageIndex: 0, fraction: 0.5 });
    expect(positionAt(boxes, 832 + 100)).toEqual({ pageIndex: 1, fraction: 0.25 });
  });

  it('counts the space above a page as that page, below 0', () => {
    const boxes = at(1);
    expect(positionAt(boxes, 0)).toEqual({ pageIndex: 0, fraction: -16 / 800 });
    expect(positionAt(boxes, 824)).toEqual({ pageIndex: 1, fraction: -8 / 400 });
    // Past the last page: the last one.
    expect(positionAt(boxes, 5000)!.pageIndex).toBe(2);
    expect(positionAt([], 0)).toBeNull();
  });

  it('holds across zooms: the same place of the same page', () => {
    const position = positionAt(at(1), 832 + 100)!;
    const half = at(0.5);
    const top = scrollOfPosition(half, position)!;
    expect(top).toBe(half[1]!.top + 50);
    expect(positionAt(half, top)).toEqual(position);
  });

  it('refuses what is no position', () => {
    expect(scrollOfPosition([], { pageIndex: 0, fraction: 0 })).toBeNull();
    expect(scrollOfPosition(at(1), { pageIndex: 1, fraction: NaN })).toBeNull();
    // A page past the end is the last one.
    expect(scrollOfPosition(at(1), { pageIndex: 9, fraction: 0 })).toBe(at(1)[2]!.top);
  });
});

// #1793: the book's openings, facing pages at the spine.
describe('openings', () => {
  const page = { width: 600, height: 800 };
  const sidesOf = (count: number, offset: number, rightBound: boolean) => openingPlaces(count, offset, rightBound).map((p) => `${p.side[0]}${p.row}`).join(' ');

  it('pairs a verso with the recto after it, the first page alone on the right of a left-bound book', () => {
    expect(sidesOf(5, 0, false)).toBe('r0 l1 r1 l2 r2');
    // An even count: the last page is a verso without a partner.
    expect(sidesOf(4, 0, false)).toBe('r0 l1 r1 l2');
  });

  it('opens a right-bound book the other way', () => {
    expect(sidesOf(5, 0, true)).toBe('l0 r1 l1 r2 l2');
  });

  it('starts on the side the document starts in its book', () => {
    // A chapter whose first page is a verso: it faces the page after it.
    expect(sidesOf(4, 1, false)).toBe('l0 r0 l1 r1');
    expect(sidesOf(4, 3, true)).toBe('r0 l0 r1 l1');
    expect(sidesOf(3, 2, false)).toBe('r0 l1 r1');
    expect(openingPlaces(0, 0, false)).toEqual([]);
  });

  it('puts facing pages side by side at the spine, down the middle of the track', () => {
    const { boxes, width, height } = layoutTrack([page, page, page, page], 0.5, 16, 1000, openingPlaces(4, 0, false));
    expect(width).toBe(1000);
    expect(boxes).toEqual([
      { top: 16, left: 500, width: 300, height: 400 },
      { top: 432, left: 200, width: 300, height: 400 },
      { top: 432, left: 500, width: 300, height: 400 },
      { top: 848, left: 200, width: 300, height: 400 },
    ]);
    expect(height).toBe(848 + 400 + 16);
    // Bound on the right: the first page on the left, the pairs the other way round.
    const right = layoutTrack([page, page, page], 0.5, 16, 1000, openingPlaces(3, 0, true)).boxes;
    expect(right.map((b) => [b.top, b.left])).toEqual([[16, 200], [432, 500], [432, 200]]);
  });

  it('keeps the spine in the middle for pages of different sizes, their heads level', () => {
    // A cover wider and taller than the pages, then two openings.
    const cover = { width: 700, height: 900 };
    const small = { width: 400, height: 500 };
    const { boxes, width } = layoutTrack([cover, page, small, page], 1, 20, 1000, openingPlaces(4, 0, false));
    expect(width).toBe(2 * 700 + 40);
    expect(boxes[0]).toEqual({ top: 20, left: 720, width: 700, height: 900 });
    expect(boxes[1]).toEqual({ top: 940, left: 120, width: 600, height: 800 });
    expect(boxes[2]).toEqual({ top: 940, left: 720, width: 400, height: 500 });
    // The next opening starts under the taller page of this one.
    expect(boxes[3]!.top).toBe(940 + 800 + 20);
  });

  it('fits an opening, two pages wide', () => {
    expect(resolveZoom('fit-width', [page, page], 1232, 600, 16, 0.1, 8, true)).toBe(1);
    expect(resolveZoom('fit-width', [page, page], 1232, 600, 16)).toBe(2);
    expect(resolveZoom('fit-page', [page, page], 1232, 432, 16, 0.1, 8, true)).toBe(0.5);
    expect(resolveZoom(1.5, [page], 1000, 600, 16, 0.1, 8, true)).toBe(1.5);
  });

  it('finds both pages of an opening in view, and each page under a point', () => {
    const { boxes } = layoutTrack([page, page, page, page, page], 0.5, 16, 1000, openingPlaces(5, 0, false));
    expect(pagesInView(boxes, 440, 300)).toEqual([1, 2]);
    expect(pageMostInView(boxes, 440, 300)).toBe(1);
    expect(trackToPage(boxes, 0.5, 0, 300, 500)).toEqual({ pageIndex: 1, x: 200, y: 136 });
    expect(trackToPage(boxes, 0.5, 0, 600, 500)).toEqual({ pageIndex: 2, x: 200, y: 136 });
    expect(pageToTrack(boxes, 0.5, 0, 2, 200, 136)).toEqual({ x: 600, y: 500 });
    // Beside a page that stands alone there is no page.
    expect(trackToPage(boxes, 0.5, 0, 300, 100)).toBeNull();
    expect(positionAt(boxes, 632)).toEqual({ pageIndex: 1, fraction: 0.5 });
  });

  it('steps by openings, and by pages in a column', () => {
    const { boxes } = layoutTrack([page, page, page, page, page, page], 0.5, 16, 1000, openingPlaces(6, 0, false));
    expect([0, 1, 2, 3, 4, 5].map((i) => pageByRow(boxes, i, 1))).toEqual([1, 3, 3, 5, 5, 5]);
    expect([0, 1, 2, 3, 4, 5].map((i) => pageByRow(boxes, i, -1))).toEqual([0, 0, 0, 1, 1, 3]);
    const column = layoutTrack([page, page, page], 0.5, 16, 1000).boxes;
    expect([0, 1, 2].map((i) => pageByRow(column, i, 1))).toEqual([1, 2, 2]);
    expect([0, 1, 2].map((i) => pageByRow(column, i, -1))).toEqual([0, 0, 1]);
  });
});
