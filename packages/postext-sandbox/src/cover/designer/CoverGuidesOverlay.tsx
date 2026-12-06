'use client';

// The sheet's guides over the preview (#1776): passes every pointer
// through, so the designer under it keeps working.

import { useMemo } from 'react';
import type { VDTDocument } from 'postext';
import type { BuiltCover } from 'postext/production';
import { coverGuideShapes, GUIDE_COLOR, shownFamilies, type GuidesState } from '../coverGuides.js';
import { sheetSpace } from './sheetSpace.js';

export function CoverGuidesOverlay({ built, doc, families }: { built: BuiltCover; doc: VDTDocument; families: GuidesState['families'] }) {
  const v = useMemo(() => sheetSpace(built.sheet, doc).viewBox, [built.sheet, doc]);
  const shapes = useMemo(() => coverGuideShapes(built, shownFamilies(families)), [built, families]);
  return (
    <svg viewBox={`${v.x} ${v.y} ${v.width} ${v.height}`} className="pointer-events-none absolute inset-0 h-full w-full" aria-hidden="true">
      {shapes.map((s, i) => {
        const stroke = GUIDE_COLOR[s.family];
        const dash = s.dashed ? '2 2' : undefined;
        return s.kind === 'line'
          ? <line key={i} x1={s.x1} y1={s.y1} x2={s.x2} y2={s.y2} stroke={stroke} strokeWidth={1} strokeDasharray={dash} vectorEffect="non-scaling-stroke" opacity={0.8} />
          : <rect key={i} x={s.rect.x} y={s.rect.y} width={s.rect.width} height={s.rect.height} fill={s.filled ? stroke : 'none'} fillOpacity={s.filled ? 0.3 : undefined} stroke={stroke} strokeWidth={1} strokeDasharray={dash} vectorEffect="non-scaling-stroke" opacity={0.8} />;
      })}
    </svg>
  );
}
