'use client';

import { useState } from 'react';
import { Plus, Trash2 } from '../icons/index.js';
import type { FontVariationFamily } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { Button, IconButton } from '../ui/index.js';

/** `wdth=75, GRAD=-50` as axis values by tag; a piece that is not
 *  `tag=number` is left out. */
export function parseAxes(text: string): Record<string, number> | undefined {
  const axes: Record<string, number> = {};
  for (const piece of text.split(/[,\s]+/)) {
    const eq = piece.indexOf('=');
    if (eq <= 0) continue;
    const tag = piece.slice(0, eq).trim();
    const value = Number(piece.slice(eq + 1));
    if (tag.length === 4 && Number.isFinite(value)) axes[tag] = value;
  }
  return Object.keys(axes).length > 0 ? axes : undefined;
}

/** Axis values written the way `parseAxes` reads them. */
export function axesText(axes: Record<string, number> | undefined): string {
  return Object.entries(axes ?? {}).map(([tag, value]) => `${tag}=${value}`).join(', ');
}

const FIELD = 'min-w-0 flex-1 rounded border bg-transparent px-1.5 py-1 text-xs';
const FIELD_STYLE: React.CSSProperties = { borderColor: 'var(--rule)', color: 'var(--foreground)' };

/** The book's variation families (#2015): styles of a variable font at
 *  chosen axes, named so any font field can use them. */
export function VariationFamilies() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const families: FontVariationFamily[] = useSandboxSelector((s) => s.config.fontVariations ?? []);
  const write = (next: FontVariationFamily[]) =>
    dispatch({ type: 'UPDATE_CONFIG', payload: { fontVariations: next.length > 0 ? next : undefined } });
  const set = (i: number, partial: Partial<FontVariationFamily>) =>
    write(families.map((f, j) => (j === i ? { ...f, ...partial } : f)));
  const add = () => {
    let n = families.length + 1;
    while (families.some((f) => f.name === `${labels.fontVariationsNewName} ${n}`)) n++;
    write([...families, { name: `${labels.fontVariationsNewName} ${n}`, family: '' }]);
  };

  return (
    <section className="mb-4">
      <h3 className="mb-1 text-[0.72rem] font-semibold tracking-[0.12em] text-(--slate) pt-caps">
        {labels.fontVariations}
      </h3>
      <p className="mb-2 text-[0.68rem] leading-[1.4] text-(--slate)">{labels.fontVariationsTooltip}</p>
      {families.map((f, i) => (
        <VariationRow key={i} family={f} onChange={(p) => set(i, p)} onRemove={() => write(families.filter((_, j) => j !== i))} />
      ))}
      <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={add}>
        {labels.fontVariationsAdd}
      </Button>
    </section>
  );
}

function VariationRow({ family, onChange, onRemove }: {
  family: FontVariationFamily;
  onChange: (partial: Partial<FontVariationFamily>) => void;
  onRemove: () => void;
}) {
  const labels = useSandboxLabels();
  const [axes, setAxes] = useState(axesText(family.axes));
  return (
    <div className="mb-2 flex flex-col gap-1 rounded border p-2" style={{ borderColor: 'var(--rule)' }}>
      <div className="flex items-center gap-1">
        <input dir="auto" type="text" className={FIELD} style={FIELD_STYLE} aria-label={labels.fontVariationsName}
          placeholder={labels.fontVariationsName} value={family.name}
          onChange={(e) => onChange({ name: e.target.value })} />
        <IconButton label={labels.fontVariationsRemove} icon={<Trash2 size={12} />} onClick={onRemove} />
      </div>
      <input dir="auto" type="text" className={FIELD} style={FIELD_STYLE} aria-label={labels.fontVariationsFamily}
        placeholder={labels.fontVariationsFamily} value={family.family}
        onChange={(e) => onChange({ family: e.target.value })} />
      <input dir="auto" type="text" className={FIELD} style={FIELD_STYLE} aria-label={labels.fontVariationsInstance}
        placeholder={labels.fontVariationsInstance} value={family.instance ?? ''}
        onChange={(e) => onChange({ instance: e.target.value.trim() ? e.target.value : undefined })} />
      <input dir="ltr" type="text" className={FIELD} style={FIELD_STYLE} aria-label={labels.fontVariationsAxes}
        placeholder={labels.fontVariationsAxesPlaceholder} value={axes}
        onChange={(e) => setAxes(e.target.value)}
        onBlur={() => onChange({ axes: parseAxes(axes) })} />
    </div>
  );
}
