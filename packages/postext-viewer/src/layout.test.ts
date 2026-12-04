import { describe, expect, it } from 'vitest';
import { layoutTrack, pageMostInView, pagesInView, pageToTrack, resolveZoom, scrollFor, shownSizes, trackToPage } from './layout.js';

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
