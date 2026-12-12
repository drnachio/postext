import { renderToPdf } from 'postext-pdf';
import { Options } from '../args';
import type { CommandContext } from '../context';
import { loadBook } from '../input';
import { selectChapters } from '../layout';
import { pdfOptions } from '../outputs/pdf';
import { crossrefJob, JATS_PACKAGES, jatsSettings, writeJats } from '../outputs/jats';
import { defaultOutput, openAndLayOut } from '../session';

export default async function jats(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  const book = await reporter.time('read', () => loadBook(ctx.inputs, opts, reporter));
  const pkg = opts.choice('package', JATS_PACKAGES);
  const out = opts.string('out') ?? defaultOutput(ctx, book, pkg ? '.zip' : '.xml');
  const settings = jatsSettings(opts);
  const crossref = crossrefJob(opts);
  let pdf: Uint8Array | undefined;
  if (opts.flag('with-pdf')) {
    // The typeset article beside the XML: the book laid out as for
    // `postext pdf` (here --profile is the JATS profile, not an ICC one).
    const { fonts, layout } = await openAndLayOut(ctx, undefined, book);
    const pdfOpts = new Options(Object.fromEntries(Object.entries(opts.values).filter(([k]) => k !== 'profile')));
    pdf = await reporter.time('pdf', async () => renderToPdf(layout.docs, await pdfOptions(book, fonts, pdfOpts, reporter)));
  }
  await writeJats(book, {
    chapters: selectChapters(book, opts), settings,
    ...(pkg ? { package: pkg } : {}), ...(pdf ? { pdf } : {}), ...(crossref ? { crossref } : {}),
  }, reporter, out);
}
