// The SCORM tab and WebMCP export the same organization. Keep every
// chapter in the input so numbered exercises and references retain their
// book context. The writer selects the requested units.
import type { LayoutWorkerHandle } from 'postext/worker';
import { renderToScorm, type RenderToScormOptions } from 'postext-scorm';
import { layOutBookPrint, type BookPrintChainInput } from '../book/printChain.js';
import { collectEpubFonts, epubResourceBytes, epubSvgFonts } from './inputs.js';
import { publishCourse } from './native.js';

interface CourseInput extends BookPrintChainInput {
  publish?: LayoutWorkerHandle['publish'];
  onInputs?: () => void;
}

export async function writeCourse(input: CourseInput, options: RenderToScormOptions): Promise<Uint8Array> {
  const { config, chapters, resources, publish } = input;
  options.signal?.throwIfAborted();
  const source = publish ? { publish } : { docs: await layOutBookPrint(input) };
  options.signal?.throwIfAborted();
  input.onInputs?.();
  const { fonts, registered } = await collectEpubFonts(config, source.docs, chapters.map(c => c.markdown));
  options.signal?.throwIfAborted();
  const request = { ...options, fonts, resourceBytes: epubResourceBytes(), svgFonts: epubSvgFonts() };
  if (source.publish) {
    const result = await publishCourse({
      publish: source.publish, chapters, resources, config, start: input.plan.chapters[0]?.continuation,
      options: request, registered,
    });
    return result.bytes;
  }
  return renderToScorm(source.docs, request);
}
