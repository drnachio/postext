import { renderToPdf } from 'postext-pdf';
import type { CommandContext } from '../context';
import { loadBook } from '../input';
import { selectChapters } from '../layout';
import { pdfOptions } from '../outputs/pdf';
import { BITS_PACKAGES, bitsSettings, writeBits } from '../outputs/jats';
import { defaultOutput, openAndLayOut } from '../session';

export default async function bits(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  const book = await reporter.time('read', () => loadBook(ctx.inputs, opts, reporter));
  const pkg = !!opts.choice('package', BITS_PACKAGES);
  const out = opts.string('out') ?? defaultOutput(ctx, book, pkg ? '.zip' : '.xml');
  let pdf: Uint8Array | undefined;
  if (opts.flag('with-pdf')) {
    // The typeset book beside the XML, laid out as for `postext pdf`.
    const { fonts, layout } = await openAndLayOut(ctx, undefined, book);
    pdf = await reporter.time('pdf', async () => renderToPdf(layout.docs, await pdfOptions(book, fonts, opts, reporter)));
  }
  await writeBits(book, { chapters: selectChapters(book, opts), settings: bitsSettings(opts), ...(pkg ? { package: true } : {}), ...(pdf ? { pdf } : {}) }, reporter, out);
}
