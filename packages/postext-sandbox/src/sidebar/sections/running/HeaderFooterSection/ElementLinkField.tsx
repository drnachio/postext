'use client';

import type { DesignElement } from 'postext';
import { useSandboxLabels } from '../../../../context/SandboxContext.js';
import { TextInput } from '../../../../controls/index.js';

type LinkableElement = Exclude<DesignElement, { kind: 'connector' | 'cut' }>;

/** Optional link target (`https://…`, `#toc`, `#sec-intro`, or `{attr.url}`) on a
 *  design-slot element (header, footer, folio, heading, box, decoration) (#1948). */
export function ElementLinkField({ raw, onChange }: { raw: LinkableElement; onChange: (next: LinkableElement) => void }) {
  const labels = useSandboxLabels();
  const setLink = (value: string) => {
    const next = { ...raw };
    if (value.trim() === '') delete next.link;
    else next.link = value;
    onChange(next);
  };
  return (
    <TextInput
      label={labels.headerFooterElementLink}
      value={raw.link ?? ''}
      onChange={setLink}
      placeholder={labels.headerFooterElementLinkPlaceholder}
      tooltip={labels.headerFooterElementLinkTooltip}
      isDefault={raw.link === undefined}
      onReset={() => setLink('')}
    />
  );
}
