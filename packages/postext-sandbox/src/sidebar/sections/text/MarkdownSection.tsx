'use client';

// Which Markdown the book is read in (#1950): GitHub-flavoured Markdown
// (pipe tables, images on a line of their own, thematic breaks, reference
// links and autolinks turned into tables, pictures, section breaks and
// links), or Postext's own alone, as books made before 1.119 read it.
// What a thematic break prints is a body text setting (Body text ›
// Section break).

import { memo } from 'react';
import type { PostextConfig } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { CollapsibleSection, SelectInput } from '../../../controls/index.js';

type MarkdownConfig = NonNullable<PostextConfig['markdown']>;
type MarkdownCompat = NonNullable<MarkdownConfig['compat']>;

export const MarkdownSection = memo(function MarkdownSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const raw = useSandboxSelector((s) => s.config.markdown);
  const compat: MarkdownCompat = raw?.compat === 'none' ? 'none' : 'gfm';

  const write = (next: MarkdownConfig | undefined) => {
    const empty = !next || Object.keys(next).length === 0;
    dispatch({ type: 'UPDATE_CONFIG', payload: { markdown: empty ? undefined : next } });
  };
  const resetCompat = () => {
    if (!raw) return;
    const next = { ...raw };
    delete next.compat;
    write(next);
  };

  return (
    <CollapsibleSection
      title={labels.markdownSection}
      sectionId="markdown"
      onReset={() => write(undefined)}
      hasOverrides={raw !== undefined && Object.keys(raw).length > 0}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.resetSectionConfirm}
    >
      <SelectInput
        label={labels.markdownCompat}
        value={compat}
        options={[
          { value: 'gfm', label: labels.markdownCompatGfm },
          { value: 'none', label: labels.markdownCompatNone },
        ]}
        onChange={(v) => (v === 'gfm' ? resetCompat() : write({ ...raw, compat: v as MarkdownCompat }))}
        tooltip={labels.markdownCompatTooltip}
        variant="segmented"
        isDefault={compat === 'gfm'}
        onReset={resetCompat}
      />
    </CollapsibleSection>
  );
});
