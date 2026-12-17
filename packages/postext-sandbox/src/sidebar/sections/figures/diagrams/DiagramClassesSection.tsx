'use client';

// The book's diagram classes (#1958): a look a diagram gives a box or a
// line by name (`A:::critical`, `class A critical`, `classDef critical`),
// so the colours stay in the book's settings and out of the diagram.
import { memo, useMemo, useState } from 'react';
import { Plus, Trash2 } from '../../../../icons/index.js';
import { diagramLookOf } from 'postext';
import type { ColorValue, DiagramClassConfig, Dimension } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { CollapsibleSection, ColorPicker, DimensionInput, FieldGroup, ItemCard, ItemCardListActions, moveCardState, NumberInput, openCard, ToggleSwitch } from '../../../../controls/index.js';
import { FieldRow } from '../../../../controls/FieldRow.js';
import { Button, ConfirmPopover, IconButton } from '../../../../ui/index.js';
import { SearchScope } from '../../../search/SearchScope.js';
import type { DiagramLook } from './DiagramLayerFields.js';
import { nextId, slugId } from './diagramOptions.js';

const inputClass = 'min-w-0 flex-1 rounded border bg-transparent px-1.5 py-1 text-xs';
const inputStyle = { borderColor: 'var(--pt-control-border)', color: 'var(--foreground)' } as const;
const hexValue = (hex: string | null | undefined): ColorValue => ({ hex: hex && hex !== 'none' ? hex : 'transparent', model: 'hex' });

type NodeField = keyof NonNullable<DiagramClassConfig['node']>;
type EdgeField = keyof NonNullable<DiagramClassConfig['edge']>;

interface ClassCardProps {
  cls: DiagramClassConfig;
  look: DiagramLook;
  otherIds: Set<string>;
  onChange: (next: DiagramClassConfig) => void;
  onRename: (id: string) => void;
  onRemove: () => void;
}

/** One class: id and name, then what it sets on boxes and on lines. */
export function DiagramClassCard({ cls, look, otherIds, onChange, onRename, onRemove }: ClassCardProps) {
  const labels = useSandboxLabels();
  const [idDraft, setIdDraft] = useState(cls.id);
  const slug = slugId(idDraft);
  const taken = slug.length > 0 && slug !== cls.id && otherIds.has(slug);
  const shown = look.classes[cls.id];
  const pt = (px: number): Dimension => ({ value: Math.round(((px * 72) / look.dpi) * 100) / 100, unit: 'pt' });
  const setNode = (field: NodeField, value: unknown) => {
    const node: Record<string, unknown> = { ...(cls.node ?? {}) };
    if (value === undefined) delete node[field];
    else node[field] = value;
    const next: DiagramClassConfig = { ...cls, node: node as DiagramClassConfig['node'] };
    if (Object.keys(node).length === 0) delete next.node;
    onChange(next);
  };
  const setEdge = (field: EdgeField, value: unknown) => {
    const edge: Record<string, unknown> = { ...(cls.edge ?? {}) };
    if (value === undefined) delete edge[field];
    else edge[field] = value;
    const next: DiagramClassConfig = { ...cls, edge: edge as DiagramClassConfig['edge'] };
    if (Object.keys(edge).length === 0) delete next.edge;
    onChange(next);
  };
  const commitId = () => {
    if (slug.length === 0 || taken) { setIdDraft(cls.id); return; }
    setIdDraft(slug);
    if (slug !== cls.id) onRename(slug);
  };
  const fillNone = cls.node?.fill === 'none';

  return (
    <SearchScope title={`${cls.name ?? ''} ${cls.id}`} overridden>
      <ItemCard
        list="diagramClasses"
        id={cls.id}
        styleId={cls.id}
        title={cls.name || cls.id}
        subtitle={cls.name && cls.name !== cls.id ? cls.id : undefined}
        actions={
          <ConfirmPopover message={labels.diagramClassDeleteConfirm} onConfirm={onRemove}>
            {({ open }) => <IconButton label={labels.diagramClassDelete} icon={<Trash2 size={13} />} destructive onClick={open} />}
          </ConfirmPopover>
        }
      >
        <div className="mb-2 flex flex-col gap-2">
          <FieldRow stacked label={labels.idLabel} tooltip={labels.diagramClassIdHint} className="mb-0">
            <input
              dir="ltr"
              type="text"
              value={idDraft}
              onChange={(e) => setIdDraft(e.target.value)}
              onBlur={commitId}
              onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); e.currentTarget.blur(); } }}
              aria-label={labels.idLabel}
              className={inputClass}
              style={{ ...inputStyle, borderColor: slug.length === 0 || taken ? 'var(--destructive)' : 'var(--rule)' }}
            />
          </FieldRow>
          <FieldRow stacked label={labels.scoreStyleNameLabel} className="mb-0">
            <input
              dir="auto"
              type="text"
              value={cls.name ?? ''}
              onChange={(e) => onChange({ ...cls, name: e.target.value.length > 0 ? e.target.value : undefined })}
              aria-label={labels.scoreStyleNameLabel}
              placeholder={cls.id}
              className={inputClass}
              style={inputStyle}
            />
          </FieldRow>
        </div>
        <FieldGroup title={labels.diagramsNodeGroup}>
          {!fillNone && (
            <ColorPicker
              label={labels.diagramsFill}
              value={(cls.node?.fill as ColorValue | undefined) ?? hexValue(shown?.node?.fill ?? look.node.fill)}
              onChange={(v) => setNode('fill', v)}
              isDefault={cls.node?.fill === undefined}
              onReset={() => setNode('fill', undefined)}
              fieldId={`diagramClasses-${cls.id}-fill`}
            />
          )}
          <ToggleSwitch label={labels.diagramsNoFill} checked={fillNone} onChange={(v) => setNode('fill', v ? 'none' : undefined)} isDefault={cls.node?.fill === undefined} onReset={() => setNode('fill', undefined)} />
          <ColorPicker
            label={labels.diagramsStroke}
            value={cls.node?.stroke ?? hexValue(shown?.node?.stroke ?? look.node.stroke)}
            onChange={(v) => setNode('stroke', v)}
            isDefault={cls.node?.stroke === undefined}
            onReset={() => setNode('stroke', undefined)}
            fieldId={`diagramClasses-${cls.id}-stroke`}
          />
          <DimensionInput
            label={labels.diagramsStrokeWidth}
            value={cls.node?.strokeWidth ?? pt(shown?.node?.strokeWidth ?? look.node.strokeWidth)}
            onChange={(v) => setNode('strokeWidth', v)}
            step={0.05}
            units={['pt', 'mm', 'px']}
            isDefault={cls.node?.strokeWidth === undefined}
            onReset={() => setNode('strokeWidth', undefined)}
          />
          <ColorPicker
            label={labels.diagramsTextColor}
            value={cls.node?.textColor ?? hexValue(shown?.node?.text ?? look.node.text)}
            onChange={(v) => setNode('textColor', v)}
            isDefault={cls.node?.textColor === undefined}
            onReset={() => setNode('textColor', undefined)}
            fieldId={`diagramClasses-${cls.id}-textColor`}
          />
          <NumberInput
            label={labels.diagramClassFontWeight}
            value={cls.node?.fontWeight ?? shown?.node?.fontWeight ?? look.font.weight}
            onChange={(v) => setNode('fontWeight', v)}
            min={100}
            max={900}
            step={100}
            isDefault={cls.node?.fontWeight === undefined}
            onReset={() => setNode('fontWeight', undefined)}
          />
          <ToggleSwitch label={labels.diagramsDash} checked={cls.node?.dash ?? shown?.node?.dash ?? false} onChange={(v) => setNode('dash', v)} isDefault={cls.node?.dash === undefined} onReset={() => setNode('dash', undefined)} />
        </FieldGroup>
        <FieldGroup title={labels.diagramsEdgeGroup}>
          <ColorPicker
            label={labels.diagramsEdgeColor}
            value={cls.edge?.color ?? hexValue(shown?.edge?.color ?? look.edge.color)}
            onChange={(v) => setEdge('color', v)}
            isDefault={cls.edge?.color === undefined}
            onReset={() => setEdge('color', undefined)}
            fieldId={`diagramClasses-${cls.id}-edgeColor`}
          />
          <DimensionInput
            label={labels.diagramsEdgeWidth}
            value={cls.edge?.width ?? pt(shown?.edge?.width ?? look.edge.width)}
            onChange={(v) => setEdge('width', v)}
            step={0.05}
            units={['pt', 'mm', 'px']}
            isDefault={cls.edge?.width === undefined}
            onReset={() => setEdge('width', undefined)}
          />
          <ToggleSwitch label={labels.diagramsDash} checked={cls.edge?.dash ?? shown?.edge?.dash ?? false} onChange={(v) => setEdge('dash', v)} isDefault={cls.edge?.dash === undefined} onReset={() => setEdge('dash', undefined)} />
        </FieldGroup>
      </ItemCard>
    </SearchScope>
  );
}

export const DiagramClassesSection = memo(function DiagramClassesSection() {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const config = useSandboxSelector((s) => s.config);
  const raw = config.diagrams;
  const classes = raw?.classes ?? [];
  const look = useMemo(() => diagramLookOf(config, 'flowchart'), [config]);

  const write = (next: DiagramClassConfig[]) => {
    const diagrams = { ...(raw ?? {}) };
    if (next.length > 0) diagrams.classes = next;
    else delete diagrams.classes;
    dispatch({ type: 'UPDATE_CONFIG', payload: { diagrams: Object.keys(diagrams).length > 0 ? diagrams : undefined } });
  };
  const add = () => {
    const id = nextId('class', new Set(classes.map((c) => c.id)));
    openCard('diagramClasses', id);
    write([...classes, { id, name: labels.diagramClassNewName }]);
  };

  return (
    <CollapsibleSection
      title={labels.diagramClassesSection}
      sectionId="diagramClasses"
      hasOverrides={classes.length > 0}
      onReset={() => write([])}
      resetLabel={labels.reset}
      resetConfirmMessage={labels.diagramClassesResetConfirm}
    >
      {classes.length === 0 && <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.diagramClassesEmpty}</p>}
      <ItemCardListActions list="diagramClasses" ids={classes.map((c) => c.id)} />
      {classes.map((cls) => (
        <DiagramClassCard
          key={cls.id}
          cls={cls}
          look={look}
          otherIds={new Set(classes.filter((c) => c.id !== cls.id).map((c) => c.id))}
          onChange={(next) => write(classes.map((c) => (c.id === cls.id ? next : c)))}
          onRename={(id) => {
            moveCardState('diagramClasses', cls.id, id);
            write(classes.map((c) => (c.id === cls.id ? { ...c, id } : c)));
          }}
          onRemove={() => write(classes.filter((c) => c.id !== cls.id))}
        />
      ))}
      <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={add} className="mt-1">
        {labels.diagramClassAdd}
      </Button>
    </CollapsibleSection>
  );
});
