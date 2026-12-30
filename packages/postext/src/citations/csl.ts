import type { BibliographyOutput, CitationClusterInput, CitationProcessor, CitationProcessorOptions } from './types.js';
import { readyLanguageSession } from '../session/language.js';

interface Result {
  citations: string[];
  bibliography: BibliographyOutput;
  numbers: Record<string, number>;
}

/**
 * Format a sequence with the Rust processor used for layout. A browser
 * must finish initLineBreaker() before this synchronous call. The locale
 * XML option lets callers supply their own translation of the CSL terms.
 */
export function createCslProcessor(options: CitationProcessorOptions, localeXml?: string): CitationProcessor {
  const { items, ...style } = options;
  const session = readyLanguageSession();
  const settings = { ...style, localeXml };
  const description = session.request<Pick<CitationProcessor, 'kind' | 'numeric' | 'terms'>>('formatCsl', settings);
  let current: readonly CitationClusterInput[] = [];
  let result: Result | undefined;
  let numbers: Result['numbers'] = {};
  const render = (clusters: readonly CitationClusterInput[], ids?: readonly string[]) =>
    session.request<Result>('formatCsl', { ...settings, items, clusters, ids });
  return {
    ...description,
    cite(clusters) {
      const out = render(clusters);
      current = clusters;
      numbers = out.numbers;
      result = out;
      return out.citations;
    },
    bibliography(ids) {
      if (ids) {
        const out = render(current, ids);
        numbers = out.numbers;
        return out.bibliography;
      }
      return (result ??= render(current)).bibliography;
    },
    citationNumbers() {
      return new Map(Object.entries(numbers).sort((a, b) => a[1] - b[1]));
    },
  };
}
