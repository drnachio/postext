'use client';

import {
  DEFAULT_MAIN_COLOR,
  DESIGN_BLEND_MODES,
  type DesignBlendMode,
  type DesignPathGroupElement,
  type DesignPathGroupItem,
  type Dimension,
  type ElementSize,
  type PageParity,
  type ResolvedDesignPathGroupElement,
} from 'postext';
import { useSandboxLabels } from '../../../../../context/SandboxContext.js';
import { ColorPicker, DimensionInput, NumberInput, PaintFillPicker, SelectInput, ToggleSwitch } from '../../../../../controls/index.js';
import { Button } from '../../../../../ui/index.js';
import { Plus, Trash2 } from '../../../../../icons/index.js';
import { PlacementFields, PagesSelect, type Sibling } from '../PlacementFields.js';
import { SizeToFields, isSizeTo, type FrameTarget } from '../sizeTo.js';
import type { SlotKind } from '../placementAdapter.js';
import { CheckedTextField } from '../shapeFields.js';
import { checkPathData } from '../shapeEdits.js';

const DEFAULT_SIZE_DIM: Dimension = { value: 20, unit: 'pt' };
const DEFAULT_STROKE_WIDTH: Dimension = { value: 0.5, unit: 'pt' };

function sizeDim(size: ElementSize | undefined, fallback: Dimension): Dimension {
  if (size && typeof size === 'object' && 'value' in size) return size;
  return fallback;
}

interface Props {
  raw: DesignPathGroupElement;
  resolved: ResolvedDesignPathGroupElement;
  slotKind: SlotKind;
  siblings?: Sibling[];
  frames?: FrameTarget[];
  onChange: (next: DesignPathGroupElement) => void;
}

/** Editor for compact multi-path `kind: 'pathGroup'` elements (#2289). */
export function PathGroupElementEditor({ raw, resolved, slotKind, siblings = [], frames = [], onChange }: Props) {
  const labels = useSandboxLabels();
  const update = (partial: Partial<DesignPathGroupElement>) => {
    const next = { ...raw, ...partial } as Record<string, unknown>;
    for (const [k, v] of Object.entries(partial)) if (v === undefined) delete next[k];
    onChange(next as unknown as DesignPathGroupElement);
  };

  const viewBox = raw.viewBox ?? [100, 100];
  const paths = raw.paths ?? [];
  const widthSize = resolved.placement.size?.width;
  const heightSize = resolved.placement.size?.height;
  const widthTo = isSizeTo(widthSize) ? widthSize : undefined;
  const heightTo = isSizeTo(heightSize) ? heightSize : undefined;
  const width = sizeDim(widthSize, DEFAULT_SIZE_DIM);
  const height = sizeDim(heightSize, DEFAULT_SIZE_DIM);
  const updateSize = (next: { width?: ElementSize; height?: ElementSize }) =>
    update({ placement: { ...resolved.placement, size: { ...(resolved.placement.size ?? {}), ...next } } });

  const updateItem = (idx: number, partial: Partial<DesignPathGroupItem>) => {
    const next = paths.map((p, i) => {
      if (i !== idx) return p;
      const merged = { ...p, ...partial } as Record<string, unknown>;
      for (const [k, v] of Object.entries(partial)) if (v === undefined) delete merged[k];
      return merged as unknown as DesignPathGroupItem;
    });
    update({ paths: next });
  };

  const addItem = () => {
    update({ paths: [...paths, { d: 'M 0 0 L 100 0 L 100 100 L 0 100 Z', fill: { ...DEFAULT_MAIN_COLOR } }] });
  };

  const removeItem = (idx: number) => {
    update({ paths: paths.filter((_, i) => i !== idx) });
  };

  return (
    <>
      <NumberInput
        label={labels.pathViewBoxWidth}
        tooltip={labels.pathViewBoxTooltip}
        value={viewBox[0]}
        onChange={(v) => v > 0 && update({ viewBox: [v, viewBox[1]] })}
        min={0.001}
        max={100000}
        step={1}
        isDefault={raw.viewBox === undefined}
        onReset={() => update({ viewBox: undefined })}
      />
      <NumberInput
        label={labels.pathViewBoxHeight}
        value={viewBox[1]}
        onChange={(v) => v > 0 && update({ viewBox: [viewBox[0], v] })}
        min={0.001}
        max={100000}
        step={1}
        isDefault={raw.viewBox === undefined}
        onReset={() => update({ viewBox: undefined })}
      />
      <SelectInput
        variant="segmented"
        label={labels.pathAspect}
        tooltip={labels.pathAspectTooltip}
        value={raw.preserveAspectRatio ?? 'none'}
        options={[
          { value: 'none', label: labels.pathAspectNone },
          { value: 'meet', label: labels.pathAspectMeet },
        ]}
        onChange={(v) => update({ preserveAspectRatio: v === 'none' ? undefined : 'meet' })}
        isDefault={raw.preserveAspectRatio === undefined}
        onReset={() => update({ preserveAspectRatio: undefined })}
      />
      <div className="flex flex-col gap-2">
        {paths.map((item, idx) => (
          <div key={idx} className="rounded border p-2" style={{ borderColor: 'var(--rule)' }}>
            <div className="mb-1 flex items-center justify-between">
              <span className="text-[0.7rem] font-medium" style={{ color: 'var(--slate)' }}>
                {labels.pathGroupItemLabel.replace('__n__', String(idx + 1))}
              </span>
              <Button variant="ghost" size="xs" icon={<Trash2 size={11} aria-hidden="true" />} onClick={() => removeItem(idx)}>
                {labels.headerFooterDelete}
              </Button>
            </div>
            <CheckedTextField
              label={labels.pathData}
              value={item.d ?? ''}
              monospace
              check={(text) => {
                const r = checkPathData(text);
                return r.ok ? null : labels.pathDataInvalid.replace('__at__', String(r.at));
              }}
              onCommit={(d) => updateItem(idx, { d })}
            />
            <ToggleSwitch
              label={labels.pathFill}
              checked={item.fill !== undefined}
              onChange={(on) => updateItem(idx, { fill: on ? (item.fill ?? DEFAULT_MAIN_COLOR) : undefined })}
            />
            {item.fill && (
              <>
                <PaintFillPicker
                  label={labels.pathFillColor}
                  value={item.fill}
                  onChange={(fill) => updateItem(idx, { fill })}
                  fieldId={`pathGroup-fill-${raw.id}-${idx}`}
                />
                <NumberInput
                  label={labels.pathFillOpacity}
                  value={Math.round((item.fillOpacity ?? 1) * 100)}
                  onChange={(v) => {
                    const clamped = Math.max(0, Math.min(100, v));
                    updateItem(idx, { fillOpacity: clamped >= 100 ? undefined : clamped / 100 });
                  }}
                  min={0}
                  max={100}
                  step={5}
                  suffix="%"
                />
                <SelectInput
                  variant="segmented"
                  label={labels.pathFillRule}
                  value={item.fillRule ?? 'nonzero'}
                  options={[{ value: 'nonzero', label: 'nonzero' }, { value: 'evenodd', label: 'evenodd' }]}
                  onChange={(v) => updateItem(idx, { fillRule: v === 'evenodd' ? 'evenodd' : undefined })}
                />
              </>
            )}
            <ToggleSwitch
              label={labels.pathStroke}
              checked={item.stroke !== undefined}
              onChange={(on) => updateItem(idx, { stroke: on ? (item.stroke ?? DEFAULT_MAIN_COLOR) : undefined })}
            />
            {item.stroke && (
              <>
                <ColorPicker
                  label={labels.pathStrokeColor}
                  value={item.stroke}
                  onChange={(stroke) => updateItem(idx, { stroke })}
                  fieldId={`pathGroup-stroke-${raw.id}-${idx}`}
                />
                <NumberInput
                  label={labels.pathStrokeOpacity}
                  value={Math.round((item.strokeOpacity ?? 1) * 100)}
                  onChange={(v) => {
                    const clamped = Math.max(0, Math.min(100, v));
                    updateItem(idx, { strokeOpacity: clamped >= 100 ? undefined : clamped / 100 });
                  }}
                  min={0}
                  max={100}
                  step={5}
                  suffix="%"
                />
                <DimensionInput
                  label={labels.pathStrokeWidth}
                  value={item.width ?? DEFAULT_STROKE_WIDTH}
                  onChange={(widthVal) => updateItem(idx, { width: widthVal })}
                  min={0}
                  step={0.05}
                  units={['pt', 'mm', 'px']}
                />
                <SelectInput
                  variant="segmented"
                  label={labels.pathStrokeCap}
                  value={item.cap ?? 'butt'}
                  options={[{ value: 'butt', label: 'butt' }, { value: 'round', label: 'round' }, { value: 'square', label: 'square' }]}
                  onChange={(v) => updateItem(idx, { cap: v === 'butt' ? undefined : (v as 'round' | 'square') })}
                />
                <SelectInput
                  variant="segmented"
                  label={labels.pathStrokeJoin}
                  value={item.join ?? 'miter'}
                  options={[{ value: 'miter', label: 'miter' }, { value: 'round', label: 'round' }, { value: 'bevel', label: 'bevel' }]}
                  onChange={(v) => updateItem(idx, { join: v === 'miter' ? undefined : (v as 'round' | 'bevel') })}
                />
              </>
            )}
            <NumberInput
              label={labels.designOpacity}
              value={Math.round((item.opacity ?? 1) * 100)}
              onChange={(v) => {
                const clamped = Math.max(0, Math.min(100, v));
                updateItem(idx, { opacity: clamped >= 100 ? undefined : clamped / 100 });
              }}
              min={0}
              max={100}
              step={5}
              suffix="%"
            />
            <SelectInput
              label={labels.designBlendMode}
              value={item.blendMode ?? 'normal'}
              options={DESIGN_BLEND_MODES.map((m) => ({ value: m, label: m }))}
              onChange={(v) => updateItem(idx, { blendMode: v === 'normal' ? undefined : (v as DesignBlendMode) })}
            />
          </div>
        ))}
        <Button variant="outline" size="xs" icon={<Plus size={11} aria-hidden="true" />} onClick={addItem}>
          {labels.pathGroupAddItem}
        </Button>
      </div>
      {!widthTo && (
        <DimensionInput label={labels.headerFooterElementWidth} tooltip={labels.headerFooterElementWidthTooltip} value={width} onChange={(d) => updateSize({ width: d })} min={0} step={1} />
      )}
      <SizeToFields axis="width" value={widthTo} slotKind={slotKind} siblings={siblings} frames={frames} allowNone onChange={(to) => updateSize({ width: to ?? width })} />
      {!heightTo && <DimensionInput label={labels.height} value={height} onChange={(d) => updateSize({ height: d })} min={0} step={1} />}
      <SizeToFields axis="height" value={heightTo} slotKind={slotKind} siblings={siblings} frames={frames} allowNone onChange={(to) => updateSize({ height: to ?? height })} />
      <PlacementFields placement={resolved.placement} slotKind={slotKind} siblings={siblings} frames={frames} onChange={(placement) => update({ placement })} />
      <SelectInput
        label={labels.headerFooterElementParity}
        value={resolved.parity}
        options={[
          { value: 'all', label: labels.headerFooterElementParityAll },
          { value: 'odd', label: labels.headerFooterElementParityOdd },
          { value: 'even', label: labels.headerFooterElementParityEven },
        ]}
        onChange={(v) => update({ parity: v as PageParity })}
        isDefault={resolved.parity === 'all'}
        onReset={() => update({ parity: 'all' })}
      />
      <PagesSelect value={raw.pages} onChange={(pages) => update({ pages })} />
    </>
  );
}
