'use client';

import type { DesignImageSlice, Dimension } from 'postext';
import { useSandboxLabels } from '../../../../../context/SandboxContext.js';
import { DimensionInput, NestedGroup, SelectInput } from '../../../../../controls/index.js';

const DEFAULT_INSET: Dimension = { value: 10, unit: 'pt' };

export const DEFAULT_IMAGE_SLICE: DesignImageSlice = {
  top: { ...DEFAULT_INSET },
  right: { ...DEFAULT_INSET },
  bottom: { ...DEFAULT_INSET },
  left: { ...DEFAULT_INSET },
};

interface Props {
  value: DesignImageSlice;
  onChange: (next: DesignImageSlice) => void;
}

/** Nine-slice cap inset and edge/center fill controls (`fit: 'slice'`, #2310). */
export function ImageSliceFields({ value, onChange }: Props) {
  const labels = useSandboxLabels();
  const patch = (p: Partial<DesignImageSlice>) => onChange({ ...value, ...p });
  return (
    <NestedGroup>
      <DimensionInput label={labels.headerFooterImageSliceTop} value={value.top} onChange={(top) => patch({ top })} min={0} step={1} />
      <DimensionInput label={labels.headerFooterImageSliceRight} value={value.right} onChange={(right) => patch({ right })} min={0} step={1} />
      <DimensionInput label={labels.headerFooterImageSliceBottom} value={value.bottom} onChange={(bottom) => patch({ bottom })} min={0} step={1} />
      <DimensionInput label={labels.headerFooterImageSliceLeft} value={value.left} onChange={(left) => patch({ left })} min={0} step={1} />
      <SelectInput
        variant="segmented"
        label={labels.headerFooterImageSliceEdges}
        value={value.edges ?? 'stretch'}
        options={[
          { value: 'stretch', label: labels.headerFooterImageSliceStretch },
          { value: 'repeat', label: labels.headerFooterImageSliceRepeat },
        ]}
        onChange={(v) => patch({ edges: v === 'repeat' ? 'repeat' : undefined })}
        isDefault={value.edges === undefined}
        onReset={() => patch({ edges: undefined })}
      />
      <SelectInput
        variant="segmented"
        label={labels.headerFooterImageSliceCenter}
        value={value.center ?? 'stretch'}
        options={[
          { value: 'stretch', label: labels.headerFooterImageSliceStretch },
          { value: 'repeat', label: labels.headerFooterImageSliceRepeat },
          { value: 'none', label: labels.headerFooterImageSliceNone },
        ]}
        onChange={(v) => patch({ center: v === 'repeat' || v === 'none' ? v : undefined })}
        isDefault={value.center === undefined}
        onReset={() => patch({ center: undefined })}
      />
    </NestedGroup>
  );
}
