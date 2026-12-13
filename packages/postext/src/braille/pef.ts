// The braille pages as PEF (#1977): the Portable Embosser Format, the
// DAISY Consortium's XML for braille, read by embossers and braille
// displays. Rows are Unicode braille cells.

import { BLANK } from './cells.js';
import type { BrailleResult } from './types.js';

const esc = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

export interface PefOptions {
  /** `dc:identifier`; a name made from the title when left out. */
  identifier?: string;
  /** `dc:date`, `YYYY-MM-DD`. */
  date?: string;
  /** Pages printed on both sides of the sheet. Defaults to false. */
  duplex?: boolean;
}

/** The braille result as a PEF document. */
/** A row without its trailing blank cells (U+2800), read from the end. */
function trimBlankCells(row: string): string {
  let end = row.length;
  while (end > 0 && row.charCodeAt(end - 1) === 0x2800) end--;
  return row.slice(0, end);
}

export function brailleToPef(result: Pick<BrailleResult, 'pages' | 'settings' | 'title' | 'lang'>, options: PefOptions = {}): string {
  const { cellsPerLine, linesPerPage } = result.settings;
  const id = options.identifier ?? `postext-${result.title.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'book'}`;
  const meta = [
    '<dc:format>application/x-pef+xml</dc:format>',
    `<dc:identifier>${esc(id)}</dc:identifier>`,
    `<dc:title>${esc(result.title)}</dc:title>`,
    `<dc:language>${esc(result.lang)}</dc:language>`,
    ...(options.date ? [`<dc:date>${esc(options.date)}</dc:date>`] : []),
  ].map((l) => `      ${l}`).join('\n');
  const pages = result.pages
    .map((lines) => `        <page>\n${lines.map((l) => (l ? `          <row>${trimBlankCells(l.replace(/ /g, BLANK))}</row>` : '          <row/>')).join('\n')}\n        </page>`)
    .join('\n');
  return [
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<pef version="2008-1" xmlns="http://www.daisy.org/ns/2008/pef">',
    '  <head>',
    '    <meta xmlns:dc="http://purl.org/dc/elements/1.1/">',
    meta,
    '    </meta>',
    '  </head>',
    '  <body>',
    `    <volume cols="${cellsPerLine}" rows="${linesPerPage}" rowgap="0" duplex="${options.duplex ? 'true' : 'false'}">`,
    '      <section>',
    pages,
    '      </section>',
    '    </volume>',
    '  </body>',
    '</pef>',
    '',
  ].join('\n');
}
