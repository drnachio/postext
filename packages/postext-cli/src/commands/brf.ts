import type { CommandContext } from '../context';
import { selectChapters } from '../layout';
import { BRAILLE_FORMATS, brailleFormatOf, brailleOptions, writeBraille } from '../outputs/braille';
import { defaultOutput, readBook } from '../session';

export default async function brf(ctx: CommandContext): Promise<void> {
  const { opts, reporter } = ctx;
  const book = await readBook(ctx);
  const asked = opts.choice('format', BRAILLE_FORMATS);
  const out = opts.string('out') ?? defaultOutput(ctx, book, `.${asked ?? 'brf'}`);
  await writeBraille(book, selectChapters(book, opts), brailleOptions(opts), brailleFormatOf(out, asked), reporter, out);
}
