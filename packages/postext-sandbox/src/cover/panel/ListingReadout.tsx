'use client';

// The book's retail listing as a platform takes it (#1777): its keywords
// with their size in bytes and its description with what shows before the
// "Read more" fold. Both are written in the first chapter's front matter;
// the checks list what breaks the platform's rules.

import type { DocumentMetadata } from 'postext';
import { listingDescription, listingKeywords, listingPreview, type ListingRules } from 'postext/production';
import { useSandboxLabels } from '../../context/SandboxContext.js';

const fill = (s: string, values: Record<string, string | number>) => Object.entries(values).reduce((t, [k, v]) => t.replaceAll(`__${k}__`, String(v)), s);
const utf8 = (s: string) => new TextEncoder().encode(s).length;

export function ListingReadout({ rules, metadata }: { rules: ListingRules; metadata: DocumentMetadata | undefined }) {
  const labels = useSandboxLabels();
  const keywords = listingKeywords(metadata);
  const description = listingDescription(metadata);
  const maxBytes = rules.keywords?.maxBytes;
  const maxChars = rules.description?.maxChars;
  const preview = description ? listingPreview(description) : null;
  return (
    <div className="flex flex-col gap-2 px-3 py-1.5 text-xs text-(--slate)">
      <p>{fill(labels.coverListingIntro, { platform: rules.platform })}</p>
      <h4 className="font-semibold">{labels.coverListingKeywords}</h4>
      {keywords.length === 0 ? (
        <p>{labels.coverListingNoKeywords}</p>
      ) : (
        <table style={{ fontVariantNumeric: 'tabular-nums' }}>
          <tbody>
            {keywords.map((k, i) => {
              const bytes = utf8(k);
              const over = maxBytes !== undefined && bytes > maxBytes;
              return (
                <tr key={i} className={over || (rules.keywords?.max !== undefined && i >= rules.keywords.max) ? 'text-(--destructive)' : undefined}>
                  <td className="py-0.5 pe-3">{k}</td>
                  <td className="py-0.5 text-end whitespace-nowrap">{maxBytes !== undefined ? fill(labels.coverListingBytes, { bytes, max: maxBytes }) : bytes}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      <h4 className="font-semibold">{labels.coverListingDescription}</h4>
      {!preview ? (
        <p>{labels.coverListingNoDescription}</p>
      ) : (
        <>
          {maxChars !== undefined && (
            <p className={[...description].length > maxChars ? 'text-(--destructive)' : undefined} style={{ fontVariantNumeric: 'tabular-nums' }}>
              {fill(labels.coverListingChars, { chars: [...description].length, max: maxChars })}
            </p>
          )}
          <p>{labels.coverListingFold}</p>
          <blockquote className="border-s-2 border-(--rule) ps-2 italic">{preview.text}</blockquote>
        </>
      )}
    </div>
  );
}
