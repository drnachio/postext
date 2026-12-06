'use client';

// The book's retail listing as a platform takes it (#1777): its keywords
// with their size against the platform's limit and its description with
// what shows before the "Read more" fold. Both are written in the first
// chapter's front matter; the checks list what breaks the platform's
// rules. Every figure is the engine's own (`listingReading`, #1799): the
// one the checks judged.

import type { DocumentMetadata } from 'postext';
import { listingReading, type ListingKeywordReading, type ListingRules } from 'postext/production';
import { useSandboxLabels } from '../../context/SandboxContext.js';
import type { SandboxLabels } from '../../types/labels.js';

const fill = (s: string, values: Record<string, string | number>) => Object.entries(values).reduce((t, [k, v]) => t.replaceAll(`__${k}__`, String(v)), s);

/** A keyword's size as its platform counts it: in bytes, or in characters
 *  when that is the limit it has. */
function keywordSize(labels: SandboxLabels, k: ListingKeywordReading): { text: string | number; over: boolean } {
  if (k.maxBytes !== undefined) return { text: fill(labels.coverListingBytes, { bytes: k.bytes, max: k.maxBytes }), over: k.bytes > k.maxBytes };
  if (k.maxChars !== undefined) return { text: fill(labels.coverListingChars, { chars: k.chars, max: k.maxChars }), over: k.chars > k.maxChars };
  return { text: k.bytes, over: false };
}

export function ListingReadout({ rules, metadata }: { rules: ListingRules; metadata: DocumentMetadata | undefined }) {
  const labels = useSandboxLabels();
  const { keywords, maxKeywords, keywordLine, description } = listingReading(metadata, rules);
  const counts = [
    description.maxChars !== undefined ? { text: fill(labels.coverListingChars, { chars: description.chars, max: description.maxChars }), over: description.chars > description.maxChars } : null,
    description.maxBytes !== undefined ? { text: fill(labels.coverListingBytes, { bytes: description.bytes, max: description.maxBytes }), over: description.bytes > description.maxBytes } : null,
  ].filter((c) => c !== null);
  return (
    <div className="flex flex-col gap-2 px-3 py-1.5 text-xs text-(--slate)">
      <p>{fill(labels.coverListingIntro, { platform: rules.platform })}</p>
      <h4 className="font-semibold">{labels.coverListingKeywords}</h4>
      {keywords.length === 0 ? (
        <p>{labels.coverListingNoKeywords}</p>
      ) : (
        <table style={{ fontVariantNumeric: 'tabular-nums' }}>
          <tbody>
            {keywords.map((k) => {
              const size = keywordSize(labels, k);
              return (
                <tr key={k.index} className={size.over || (maxKeywords !== undefined && k.index >= maxKeywords) ? 'text-(--destructive)' : undefined}>
                  <td className="py-0.5 pe-3">{k.keyword}</td>
                  <td className="py-0.5 text-end whitespace-nowrap">{size.text}</td>
                </tr>
              );
            })}
            {keywordLine.maxChars !== undefined && (
              <tr className={keywordLine.chars > keywordLine.maxChars ? 'text-(--destructive)' : undefined}>
                <td className="py-0.5 pe-3 italic">{labels.coverListingLine}</td>
                <td className="py-0.5 text-end whitespace-nowrap">{fill(labels.coverListingChars, { chars: keywordLine.chars, max: keywordLine.maxChars })}</td>
              </tr>
            )}
          </tbody>
        </table>
      )}
      <h4 className="font-semibold">{labels.coverListingDescription}</h4>
      {!description.text ? (
        <p>{labels.coverListingNoDescription}</p>
      ) : (
        <>
          {counts.map((c) => (
            <p key={c.text} className={c.over ? 'text-(--destructive)' : undefined} style={{ fontVariantNumeric: 'tabular-nums' }}>
              {c.text}
            </p>
          ))}
          <p>{labels.coverListingFold}</p>
          <blockquote className="border-s-2 border-(--rule) ps-2 italic">{description.preview.text}</blockquote>
        </>
      )}
    </div>
  );
}
