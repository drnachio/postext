'use client';

// The guides over the sheet (#1776): shown or not, and which. The bleed
// edge (#1799) starts switched off.

import { useSandboxLabels } from '../../context/SandboxContext.js';
import { ToggleSwitch } from '../../controls/index.js';
import type { SandboxLabels } from '../../types/labels.js';
import { GUIDE_FAMILIES, setGuides, useGuides, type GuideFamily } from '../coverGuides.js';
import { useCoverDesigner } from '../coverStore.js';

const FAMILY_LABEL: Record<GuideFamily, keyof SandboxLabels> = {
  trim: 'coverGuideTrim',
  folds: 'coverGuideFolds',
  safe: 'coverGuideSafe',
  barcode: 'coverGuideBarcode',
  bleed: 'coverGuideBleed',
};

export function GuideToggles({ hasBarcodeBox }: { hasBarcodeBox: boolean }) {
  const labels = useSandboxLabels();
  const guides = useGuides();
  const designer = useCoverDesigner();
  const on = guides.shown || designer.open;
  return (
    <div className="flex flex-col">
      <ToggleSwitch label={labels.coverGuidesShow} tooltip={labels.coverGuidesShowTooltip} checked={on} onChange={(shown) => setGuides({ shown })} />
      {on && GUIDE_FAMILIES.filter((f) => f !== 'barcode' || hasBarcodeBox).map((f) => (
        <ToggleSwitch key={f} label={String(labels[FAMILY_LABEL[f]])} checked={guides.families[f]} onChange={(v) => setGuides({ families: { [f]: v } })} />
      ))}
    </div>
  );
}
