'use client';

// The legend of a review of every version (#1983): each axis's colour, as
// the previews mark its blocks (a side bar) and phrases (a band), and the
// look of the text this version leaves out.
import type { ConditionAxisConfig } from 'postext';
import { reviewLegend } from 'postext';
import { useSandboxLabels } from '../../../../context/SandboxContext.js';

export function ReviewLegend({ axes }: { axes: Record<string, ConditionAxisConfig> }) {
  const labels = useSandboxLabels();
  const entries = reviewLegend(axes);
  if (entries.length === 0) return null;
  return (
    <div className="mt-2 flex flex-col gap-1 text-[0.68rem]" style={{ color: 'var(--foreground)' }} role="group" aria-label={labels.conditionsReviewLegend}>
      <p className="font-semibold">{labels.conditionsReviewLegend}</p>
      <ul className="flex flex-col gap-1">
        {entries.map((e) => (
          <li key={e.axis} className="flex min-w-0 items-center gap-1.5" data-review-axis={e.axis}>
            <span aria-hidden="true" className="inline-block h-3 w-1 shrink-0 rounded-sm" style={{ background: e.color }} />
            <span dir="auto" className="truncate">
              {e.label}
              {e.values.length > 0 && <span style={{ color: 'var(--slate)' }}>{`: ${e.values.map((v) => v.label).join(', ')}`}</span>}
            </span>
          </li>
        ))}
        <li className="flex items-center gap-1.5">
          <span aria-hidden="true" className="shrink-0 line-through" style={{ color: 'var(--slate)' }}>abc</span>
          <span>{labels.conditionsReviewLeftOut}</span>
        </li>
      </ul>
    </div>
  );
}
