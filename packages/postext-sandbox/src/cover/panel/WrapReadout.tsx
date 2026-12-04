'use client';

// The sheet's measures as a print-on-demand calculator gives them (#1776):
// the whole sheet, the spine and each panel, in millimetres, inches or
// pixels at 300 DPI.

import { useState } from 'react';
import type { ProductionSheet } from 'postext/production';
import { useSandboxLabels } from '../../context/SandboxContext.js';
import { SelectInput } from '../../controls/index.js';
import { ZONE_LABEL } from './coverLabels.js';

export type WrapUnit = 'mm' | 'in' | 'px';

/** A length, mm, in a unit: to 0.1 mm, 0.001 in, a whole pixel at
 *  300 DPI. */
export function wrapLength(mm: number, unit: WrapUnit): string {
  if (unit === 'in') return (mm / 25.4).toFixed(3);
  if (unit === 'px') return String(Math.round((mm / 25.4) * 300));
  return mm.toFixed(1);
}

export function WrapReadout({ sheet, pages, spine }: { sheet: ProductionSheet; pages: number; spine: number }) {
  const labels = useSandboxLabels();
  const [unit, setUnit] = useState<WrapUnit>('mm');
  const suffix = unit === 'px' ? ' px' : ` ${unit}`;
  const len = (mm: number) => `${wrapLength(mm, unit)}${suffix}`;
  const rows: [string, string][] = [
    [labels.coverWrapPages, String(pages)],
    [labels.coverWrapSheet, `${wrapLength(sheet.width, unit)} × ${wrapLength(sheet.height, unit)}${suffix}`],
    [labels.coverWrapSpine, len(spine)],
    ...sheet.zones.map((z): [string, string] => {
      const key = ZONE_LABEL[z.name];
      return [key ? String(labels[key]) : z.name, `${wrapLength(z.rect.width, unit)} × ${wrapLength(z.rect.height, unit)}${suffix}`];
    }),
  ];
  return (
    <div className="flex flex-col">
      <SelectInput
        label={labels.coverWrapUnit}
        value={unit}
        variant="segmented"
        options={[
          { value: 'mm', label: 'mm' },
          { value: 'in', label: 'in' },
          { value: 'px', label: labels.coverWrapPx },
        ]}
        onChange={(u) => setUnit(u as WrapUnit)}
      />
      <table className="mx-3 my-1.5 text-xs text-(--slate)" style={{ fontVariantNumeric: 'tabular-nums' }}>
        <tbody>
          {rows.map(([name, value], i) => (
            <tr key={i}>
              <th scope="row" className="py-0.5 pe-3 text-start font-normal">{name}</th>
              <td className="py-0.5 text-end">{value}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
