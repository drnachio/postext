// The files `postext diagram` writes (#2033): the drawing cropped to its
// bounds (plus --pad) at the size it prints at in its column, as SVG (the
// book's faces embedded), PDF (one page, painted by the book's PDF writer)
// or a picture (PNG, WebP, JPEG) through the CLI's canvas.

import { createHash } from 'node:crypto';
import { createCanvas } from '@napi-rs/canvas';
import { createMeasurementCache, inlineSvgFontsDetailed, type PostextConfig, type StandaloneDiagram } from 'postext';
import { buildBundle } from 'postext/bundle';
import { renderToPdf } from 'postext-pdf';
import type { Options } from '../args';
import type { FontSet } from '../fonts';
import type { Book } from '../input';
import { shapedAsMeasured } from '../layout';
import type { Reporter } from '../log';
import { pdfOptions } from '../outputs/pdf';
import { drawsSvgAtSize, loadSvgImage } from '../svgImage';
import type { DiagramTarget } from './targets';

export type DiagramFileFormat = 'svg' | 'pdf' | 'png' | 'webp' | 'jpeg';

/** How a drawing is written: its padding (px at the book's dpi) and its
 *  ground (`transparent`, or a colour). */
export interface DrawSettings {
  padPx: number;
  background: string;
  /** Embed the book's faces in an SVG (else the SVG names them only). */
  svgFonts: boolean;
  /** Pixels per inch of a picture. */
  dpi: number;
  quality: number;
}

const num = (v: number) => String(Math.round(v * 1000) / 1000);
const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** The size of the file's canvas, px at the book's dpi: the drawing as set
 *  plus the padding on every side. */
export function canvasOf(d: StandaloneDiagram, s: Pick<DrawSettings, 'padPx'>): { width: number; height: number } {
  const w = d.failed ? d.slotPx : d.widthPx;
  const h = d.failed ? Math.max(24, d.slotPx * 0.1) : d.heightPx;
  return { width: w + 2 * s.padPx, height: h + 2 * s.padPx };
}

/** The drawing as one SVG file: sized in mm (what it prints at), its ink
 *  resolved, titled with its alt text and, unless `svgFonts` is off, with
 *  the faces its words are set in embedded. A diagram that did not draw is
 *  the grey box the book prints. */
export async function diagramSvg(d: StandaloneDiagram, ink: string, s: DrawSettings, fonts: FontSet | undefined): Promise<string> {
  const { width, height } = canvasOf(d, s);
  const mm = (px: number) => `${num((px * 25.4) / d.dpi)}mm`;
  const head = [`<title>${esc(d.alt)}</title>`, d.render.description ? `<desc>${esc(d.render.description)}</desc>` : ''].join('');
  const ground = s.background !== 'transparent' ? `<rect width="${num(width)}" height="${num(height)}" fill="${esc(s.background)}"/>` : '';
  let body: string;
  if (d.failed) {
    body = `<rect x="${num(s.padPx)}" y="${num(s.padPx)}" width="${num(width - 2 * s.padPx)}" height="${num(height - 2 * s.padPx)}" fill="#ececec"/>`;
  } else {
    const natural = d.render.drawing;
    // The drawing's own SVG, nested at its scale: its viewBox keeps its px.
    const inner = natural.svg
      .replace(/^<svg\b[^>]*>/, `<svg x="${num(s.padPx)}" y="${num(s.padPx)}" width="${num(d.widthPx)}" height="${num(d.heightPx)}" viewBox="0 0 ${num(natural.widthPx)} ${num(natural.heightPx)}">`)
      .replace(/<title>[\s\S]*?<\/title>/, '')
      .replace(/<desc>[\s\S]*?<\/desc>/, '');
    body = inner.replace(/currentColor/g, ink);
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" role="img" width="${mm(width)}" height="${mm(height)}" viewBox="0 0 ${num(width)} ${num(height)}">${head}${ground}${body}</svg>\n`;
  if (!s.svgFonts || !fonts || d.failed) return svg;
  return (await inlineSvgFontsDetailed(svg, fonts.provider())).svg;
}

/** The drawing as a picture, `dpi` pixels to the inch. A JPEG has no
 *  transparency: a transparent ground is white there. */
export async function diagramPicture(d: StandaloneDiagram, ink: string, s: DrawSettings, format: 'png' | 'webp' | 'jpeg'): Promise<Uint8Array> {
  const { width, height } = canvasOf(d, s);
  const k = s.dpi / d.dpi;
  const settings = format === 'jpeg' && s.background === 'transparent' ? { ...s, background: '#ffffff' } : s;
  const svg = await diagramSvg(d, ink, { ...settings, svgFonts: false }, undefined);
  const canvas = drawsSvgAtSize(createCanvas(Math.max(1, Math.round(width * k)), Math.max(1, Math.round(height * k))));
  const image = await loadSvgImage(svg);
  canvas.getContext('2d').drawImage(image, 0, 0, canvas.width, canvas.height);
  return new Uint8Array(format === 'png' ? await canvas.encode('png') : await canvas.encode(format, s.quality));
}

/**
 * The drawing as a one-page PDF the size of the canvas, laid out and
 * painted by the book's own chain: the diagram as the only block of a page
 * with no running heads, its margins the padding, so the faces are
 * embedded, the figure is tagged with its alt text and --color-space and
 * --profile apply as they do to the book.
 */
export async function diagramPdf(
  d: StandaloneDiagram,
  target: DiagramTarget,
  book: Book,
  s: DrawSettings,
  fonts: FontSet,
  opts: Options,
  reporter: Reporter,
): Promise<Uint8Array> {
  const { width, height } = canvasOf(d, s);
  const mm = (px: number) => ({ value: Math.round(((px * 25.4) / d.dpi) * 1000) / 1000, unit: 'mm' as const });
  const pad = mm(s.padPx);
  const config: PostextConfig = {
    ...book.config,
    page: {
      ...book.config.page,
      width: mm(width),
      // A hair of room under the drawing: the page holds it whole.
      height: mm(height + 1),
      margins: { top: pad, bottom: pad, left: pad, right: pad },
      cutLines: { ...book.config.page?.cutLines, enabled: false },
      ...(s.background !== 'transparent' && /^#[0-9a-f]{6}$/i.test(s.background)
        ? { backgroundColor: { hex: s.background, model: 'hex' as const } }
        : {}),
    },
    layout: { ...book.config.layout, layoutType: 'single' },
    header: { elements: [] },
    footer: { elements: [] },
    // At the width it was drawn for: no smaller, no larger.
    diagrams: { ...book.config.diagrams, fit: 'column' },
  };
  const attrs = [
    `#${target.id.replace(/[\s}]/g, '-')}`,
    'placement="here"',
    d.theme ? `theme="${d.theme}"` : '',
    d.nudge ? `nudge="${Object.entries(d.nudge).map(([k, v]) => `${k}:${v.x},${v.y}`).join(' ')}"` : '',
    d.alt ? `alt="${d.alt.replace(/"/g, "'")}"` : '',
  ].filter(Boolean).join(' ');
  const lang = { mermaid: 'mermaid', dot: 'dot', d2: 'd2', plantuml: 'plantuml' }[target.input.format];
  const fence = '`'.repeat(Math.max(3, longestRun(target.input.source, '`') + 1));
  const markdown = `${fence}${lang} {${attrs}}\n${target.input.source.replace(/\n+$/, '')}\n${fence}\n`;
  const docs = buildBundle({ chapters: [{ markdown }], config: shapedAsMeasured(config), resources: [] }, { cache: createMeasurementCache() });
  // Only the first page is the drawing's (a later one would be empty).
  for (const doc of docs) if (doc.pages.length > 1) doc.pages.length = 1;
  const options = await pdfOptions({ ...book, config, chapters: [{ title: target.id, markdown }] }, fonts, opts, reporter);
  return renderToPdf(docs.slice(0, 1), { ...options, outlines: false });
}

function longestRun(text: string, ch: string): number {
  let best = 0;
  let run = 0;
  for (const c of text) {
    run = c === ch ? run + 1 : 0;
    if (run > best) best = run;
  }
  return best;
}

/** A digest of what was drawn: the bare drawing at its scale, so the same
 *  source in the same design and version gives the same digest whatever
 *  file it is written to. */
export function diagramDigest(d: StandaloneDiagram): string {
  return `sha256:${createHash('sha256').update(`${num(d.scale)}\u0000${d.failed ? '' : d.render.drawing.svg}`).digest('hex')}`;
}
