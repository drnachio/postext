'use client';

// The quotation marks (#1965, `typography.quotes`): straight quotes kept as
// typed, set in the document language's marks, or in pairs of the book's
// own, with the pairs it prints shown under the choice. The space inside
// (French) goes inside the outer pair only, as the engine sets it.

import { quotePairsFor, type PostextConfig, type QuotesSetting, type ResolvedQuotePairs, type TypographyConfig } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { SelectInput } from '../../../controls/index.js';
import { fill } from '../../../print/fillTokens.js';

const SPACE: Record<ResolvedQuotePairs['spaceInside'], string> = { none: '', thin: '\u{202F}', nbsp: '\u{00A0}' };

/** A pair around a word: `« abc »`. */
export function quotedSample(pair: readonly [string, string], space: ResolvedQuotePairs['spaceInside'], word: string): string {
  return `${pair[0]}${SPACE[space]}${word}${SPACE[space]}${pair[1]}`;
}

/** The pairs a setting prints in `language`, or `undefined` when quotes
 *  stay as typed. */
export function quotePairsOf(quotes: QuotesSetting | undefined, language: string): ResolvedQuotePairs | undefined {
  if (quotes === undefined || quotes === 'keep') return undefined;
  if (quotes === 'auto') return quotePairsFor(language);
  return { primary: quotes.primary, secondary: quotes.secondary, spaceInside: quotes.spaceInside ?? 'none' };
}

export function QuotesField({ language }: { language: string }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const quotes = useSandboxSelector((s) => s.config.typography?.quotes);
  const custom = typeof quotes === 'object' && quotes !== null;
  const value = custom ? 'custom' : (quotes ?? 'keep');
  const options = [
    { value: 'keep', label: labels.typographyQuotesKeep },
    { value: 'auto', label: labels.typographyQuotesAuto },
    ...(custom ? [{ value: 'custom', label: labels.typographyQuotesCustom }] : []),
  ];
  const set = (next: QuotesSetting | undefined) => {
    // `'keep'` is the default: the setting is dropped rather than stored.
    const typography: TypographyConfig | undefined = next === undefined || next === 'keep' ? undefined : { quotes: next };
    const payload: Pick<PostextConfig, 'typography'> = { typography };
    dispatch({ type: 'UPDATE_CONFIG', payload });
  };
  const pairs = quotePairsOf(quotes, language);
  const sample = labels.typographyQuotesSampleWord;
  return (
    <>
      <SelectInput
        label={labels.typographyQuotes}
        value={value}
        options={options}
        onChange={(v) => { if (v !== 'custom') set(v as 'keep' | 'auto'); }}
        tooltip={labels.typographyQuotesTooltip}
        isDefault={quotes === undefined || quotes === 'keep'}
        onReset={() => set(undefined)}
      />
      {value !== 'keep' && (
        <p className="mb-2 text-[0.7rem] text-(--slate)" aria-live="polite">
          {pairs
            ? fill(labels.typographyQuotesPreview, { primary: quotedSample(pairs.primary, pairs.spaceInside, sample), secondary: quotedSample(pairs.secondary, 'none', sample) })
            : labels.typographyQuotesNone}
        </p>
      )}
    </>
  );
}
