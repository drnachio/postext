'use client';

import {
  DESIGN_BLEND_MODES,
  isGradientFill,
  type DesignBlendMode,
  type DesignClip,
  type DesignCompositing,
  type GradientFill,
} from 'postext';
import { useSandboxLabels } from '../../../../../context/SandboxContext.js';
import { NestedGroup, NumberInput, PaintFillPicker, SelectInput, ToggleSwitch } from '../../../../../controls/index.js';
import type { Sibling } from '../PlacementFields.js';
import { CheckedTextField } from '../shapeFields.js';
import { checkPathData } from '../shapeEdits.js';

interface Props {
  value: DesignCompositing;
  /** Sibling decoration ids eligible for opt-in `avoidOverlapWith` (#2312). */
  avoidSiblings?: readonly Sibling[];
  onChange: (patch: Partial<DesignCompositing>) => void;
}

const DEFAULT_MASK_GRADIENT: GradientFill = {
  kind: 'linear',
  angle: 90,
  stops: [
    { offset: 0, color: { hex: '#000000', model: 'hex' } },
    { offset: 1, color: { hex: '#00000000', model: 'hex' } },
  ],
};

/** Shared compositing controls (opacity, blendMode, rotate, clip, mask, avoidOverlapWith) for placed design elements (#2288, #2312). */
export function CompositingFields({ value, avoidSiblings, onChange }: Props) {
  const labels = useSandboxLabels();
  const opacityPct = Math.round((value.opacity ?? 1) * 100);
  const blendMode = value.blendMode ?? 'normal';
  const rotate = value.rotate ?? 0;
  const clipKind = value.clip?.kind ?? 'none';
  const maskKind = value.mask?.kind ?? 'none';

  return (
    <>
      <NumberInput
        label={labels.designOpacity}
        tooltip={labels.designOpacityTooltip}
        value={opacityPct}
        onChange={(v) => {
          const clamped = Math.max(0, Math.min(100, v));
          onChange({ opacity: clamped >= 100 ? undefined : clamped / 100 });
        }}
        min={0}
        max={100}
        step={5}
        suffix="%"
        isDefault={value.opacity === undefined}
        onReset={() => onChange({ opacity: undefined })}
      />
      <SelectInput
        label={labels.designBlendMode}
        tooltip={labels.designBlendModeTooltip}
        value={blendMode}
        options={DESIGN_BLEND_MODES.map((m) => ({ value: m, label: m }))}
        onChange={(v) => onChange({ blendMode: v === 'normal' ? undefined : (v as DesignBlendMode) })}
        isDefault={value.blendMode === undefined}
        onReset={() => onChange({ blendMode: undefined })}
      />
      <NumberInput
        label={labels.designRotate}
        tooltip={labels.designRotateTooltip}
        value={rotate}
        onChange={(v) => onChange({ rotate: v === 0 ? undefined : v })}
        min={-360}
        max={360}
        step={5}
        suffix="°"
        isDefault={value.rotate === undefined}
        onReset={() => onChange({ rotate: undefined })}
      />
      <SelectInput
        variant="segmented"
        label={labels.designClip}
        tooltip={labels.designClipTooltip}
        value={clipKind}
        options={[
          { value: 'none', label: labels.designClipNone },
          { value: 'rect', label: labels.designClipRect },
          { value: 'path', label: labels.designClipPath },
        ]}
        onChange={(v) => {
          if (v === 'none') onChange({ clip: undefined });
          else if (v === 'rect') onChange({ clip: { kind: 'rect', rect: [0, 0, 1, 1], radius: 0 } });
          else onChange({ clip: { kind: 'path', d: 'M 0 0 L 1 0 L 1 1 L 0 1 Z', viewBox: [1, 1] } });
        }}
        isDefault={value.clip === undefined}
        onReset={() => onChange({ clip: undefined })}
      />
      {value.clip?.kind === 'rect' && (
        <NestedGroup>
          {(() => {
            const clip = value.clip as Extract<DesignClip, { kind: 'rect' }>;
            const [rx, ry, rw, rh] = clip.rect ?? [0, 0, 1, 1];
            const setRect = (next: [number, number, number, number]) => onChange({ clip: { ...clip, rect: next } });
            return (
              <>
                <NumberInput label="X" value={Math.round(rx * 100)} onChange={(v) => setRect([Math.max(0, Math.min(1, v / 100)), ry, rw, rh])} min={0} max={100} step={5} suffix="%" />
                <NumberInput label="Y" value={Math.round(ry * 100)} onChange={(v) => setRect([rx, Math.max(0, Math.min(1, v / 100)), rw, rh])} min={0} max={100} step={5} suffix="%" />
                <NumberInput label={labels.width} value={Math.round(rw * 100)} onChange={(v) => setRect([rx, ry, Math.max(0.01, Math.min(1, v / 100)), rh])} min={1} max={100} step={5} suffix="%" />
                <NumberInput label={labels.height} value={Math.round(rh * 100)} onChange={(v) => setRect([rx, ry, rw, Math.max(0.01, Math.min(1, v / 100))])} min={1} max={100} step={5} suffix="%" />
                <NumberInput label={labels.designClipRadius} value={clip.radius ?? 0} onChange={(v) => onChange({ clip: { ...clip, radius: Math.max(0, v) } })} min={0} max={500} step={1} />
              </>
            );
          })()}
        </NestedGroup>
      )}
      {value.clip?.kind === 'path' && (
        <NestedGroup>
          {(() => {
            const clip = value.clip as Extract<DesignClip, { kind: 'path' }>;
            const vb = clip.viewBox ?? [1, 1];
            return (
              <>
                <CheckedTextField
                  label={labels.pathData}
                  value={clip.d}
                  monospace
                  check={(text) => {
                    const r = checkPathData(text);
                    return r.ok ? null : labels.pathDataInvalid.replace('__at__', String(r.at));
                  }}
                  onCommit={(d) => onChange({ clip: { ...clip, d } })}
                />
                <NumberInput label={labels.pathViewBoxWidth} value={vb[0]} onChange={(v) => v > 0 && onChange({ clip: { ...clip, viewBox: [v, vb[1]] } })} min={0.001} max={100000} step={1} />
                <NumberInput label={labels.pathViewBoxHeight} value={vb[1]} onChange={(v) => v > 0 && onChange({ clip: { ...clip, viewBox: [vb[0], v] } })} min={0.001} max={100000} step={1} />
                <SelectInput
                  variant="segmented"
                  label={labels.pathFillRule}
                  value={clip.fillRule ?? 'nonzero'}
                  options={[{ value: 'nonzero', label: 'nonzero' }, { value: 'evenodd', label: 'evenodd' }]}
                  onChange={(v) => onChange({ clip: { ...clip, fillRule: v === 'evenodd' ? 'evenodd' : undefined } })}
                />
              </>
            );
          })()}
        </NestedGroup>
      )}
      <SelectInput
        variant="segmented"
        label={labels.designMask}
        tooltip={labels.designMaskTooltip}
        value={maskKind}
        options={[
          { value: 'none', label: labels.designClipNone },
          { value: 'gradient', label: labels.designMaskGradient },
        ]}
        onChange={(v) => {
          if (v === 'none') onChange({ mask: undefined });
          else onChange({ mask: { kind: 'gradient', gradient: DEFAULT_MASK_GRADIENT } });
        }}
        isDefault={value.mask === undefined}
        onReset={() => onChange({ mask: undefined })}
      />
      {value.mask?.kind === 'gradient' && (
        <NestedGroup>
          <PaintFillPicker
            label={labels.designMaskGradient}
            value={value.mask.gradient}
            onChange={(fill) => {
              if (isGradientFill(fill)) onChange({ mask: { kind: 'gradient', gradient: fill } });
            }}
          />
        </NestedGroup>
      )}
      {avoidSiblings && avoidSiblings.length > 0 && (() => {
        const selected = new Set(value.avoidOverlapWith ?? []);
        const toggle = (id: string, checked: boolean) => {
          const next = new Set(selected);
          if (checked) next.add(id);
          else next.delete(id);
          const list = [...next];
          onChange({ avoidOverlapWith: list.length > 0 ? list : undefined });
        };
        return (
          <NestedGroup>
            <div className="mb-1 text-xs font-medium" style={{ color: 'var(--ink-muted)' }} title={labels.designAvoidOverlapWithTooltip}>
              {labels.designAvoidOverlapWith}
            </div>
            {avoidSiblings.map((s) => (
              <ToggleSwitch
                key={s.id}
                label={s.id}
                checked={selected.has(s.id)}
                onChange={(on) => toggle(s.id, on)}
                isDefault={!selected.has(s.id)}
                onReset={() => toggle(s.id, false)}
              />
            ))}
          </NestedGroup>
        );
      })()}
    </>
  );
}
