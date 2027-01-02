import { afterEach, expect, it, vi } from 'vitest';
import { paintTextPath } from '../../canvas-backend/blockRender/path.js';
import type { VDTLine } from '../../vdt.js';

afterEach(() => vi.unstubAllGlobals());

function recording() {
  const built: string[] = [];
  vi.stubGlobal('Path2D', class {
    constructor(d: string) { built.push(d); }
  });
  const commands: unknown[] = [];
  let depth = 0;
  const ctx = {
    save() { depth++; },
    restore() { depth--; },
    translate(x: number, y: number) { commands.push([x, y]); },
    scale(x: number, y: number) { commands.push([x, y]); },
    transform(...matrix: number[]) { commands.push(matrix); },
    fillStyle: '', strokeStyle: '', lineWidth: 0,
    fill(path: unknown) { commands.push(['fill', this.fillStyle, path]); },
    stroke(path: unknown) { commands.push(['stroke', this.strokeStyle, this.lineWidth, path]); },
    fillText(text: string) { commands.push(['text', text]); },
  };
  return { ctx: ctx as unknown as CanvasRenderingContext2D, built, commands, depth: () => depth };
}

const makeLine = (): VDTLine => ({
  text: 'fi i', bbox: { x: 17, y: 29, width: 42, height: 24 }, baseline: 15, hyphenated: false,
  textPath: {
    outlines: ['M0 0h8v8z'],
    glyphs: [
      { id: 8, start: 0, end: 2, matrix: [0.02, 0, 0, -0.02, 2, 15], color: '#334455', outline: 0 },
      { id: 3, start: 2, end: 3, matrix: [0.02, 0, 0, -0.02, 12, 14], color: '#334455' },
      { id: 8, start: 3, end: 4, matrix: [0, -0.01, -0.01, 0, 16, 11], color: '#0099aa', outline: 0 },
    ],
  },
});

it('paints from the line box, reuses contours and scales the stroke into design units', () => {
  const { ctx, commands, built, depth } = recording();
  const line = makeLine();
  const glyphs = line.textPath!.glyphs;
  paintTextPath(ctx, line, { color: '#fff', widthPx: 1.5 });
  paintTextPath(ctx, line);
  const path = (commands[2] as unknown[])[3];
  expect(path).toBeInstanceOf(Path2D);
  expect(built).toEqual(['M0 0h8v8z']);
  expect(commands).toEqual([
    [17, 29], glyphs[0]!.matrix, ['stroke', '#fff', 150, path], glyphs[2]!.matrix, ['stroke', '#fff', 300, path],
    [17, 29], glyphs[0]!.matrix, ['fill', '#334455', path], glyphs[2]!.matrix, ['fill', '#0099aa', path],
  ]);
  expect(depth()).toBe(0);
  expect(line.text).toBe('fi i');
});

it('hands the host the whole UTF-16 cluster once when outlines cannot be embedded', () => {
  const { ctx, commands, depth } = recording();
  const line = makeLine();
  line.text = 'e\u0301';
  const base = { ...line.textPath!.glyphs[0]!, outline: undefined, font: '16px serif' };
  line.textPath = { outlines: [], glyphs: [base, { ...base, id: 43 }] };
  paintTextPath(ctx, line);
  expect(commands).toEqual([[17, 29], base.matrix, [1, -1], ['text', 'e\u0301']]);
  expect(depth()).toBe(0);
});
