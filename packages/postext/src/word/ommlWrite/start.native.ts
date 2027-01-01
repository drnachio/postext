import { loadLayoutEngine } from '../../knuthPlass/wasm/engine.js';
import { readyLanguageSession } from '../../session/language.js';
import { SessionError } from '../../session/index.js';
import type { RunOptions } from './runs.js';

function convert(tex: string, display: boolean, { font, size }: RunOptions): string | null {
  try {
    return readyLanguageSession().request<string>('formula', {
      format: 'omml', tex, display, font: font || undefined, size: size || undefined,
    });
  } catch (error) {
    // The calling document can retain the original or use an image.
    if (error instanceof SessionError) return null;
    throw error;
  }
}

export async function startConverter(): Promise<typeof convert> {
  await loadLayoutEngine();
  return convert;
}
