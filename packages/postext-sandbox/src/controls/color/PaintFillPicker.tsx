'use client';

import {
  isGradientFill,
  type ColorValue,
  type GradientFill,
  type LinearGradientFill,
  type PaintFill,
  type RadialGradientFill,
} from 'postext';
import { useSandboxLabels } from '../../context/SandboxContext.js';
import { ColorPicker } from './ColorPicker.js';
import { NumberInput } from '../inputs/NumberInput.js';
import { SelectInput } from '../inputs/SelectInput.js';
import { NestedGroup } from '../NestedGroup.js';
import { Button } from '../../ui/index.js';
import { Plus, Trash2 } from '../../icons/index.js';

interface PaintFillPickerProps {
  label: string;
  value: PaintFill;
  onChange: (fill: PaintFill) => void;
  tooltip?: string;
  isDefault?: boolean;
  onReset?: () => void;
  fieldId?: string;
}

const WHITE: ColorValue = { hex: '#ffffff', model: 'hex' };
const BLUE: ColorValue = { hex: '#2563eb', model: 'hex' };

function toSolid(fill: PaintFill): ColorValue {
  if (!isGradientFill(fill)) return fill;
  return fill.stops[0]?.color ?? BLUE;
}

function toLinear(fill: PaintFill): LinearGradientFill {
  if (isGradientFill(fill) && fill.kind === 'linear') return fill;
  const stops = isGradientFill(fill) && fill.stops.length >= 2
    ? fill.stops
    : [{ offset: 0, color: toSolid(fill) }, { offset: 1, color: WHITE }];
  return { kind: 'linear', angle: 90, stops };
}

function toRadial(fill: PaintFill): RadialGradientFill {
  if (isGradientFill(fill) && fill.kind === 'radial') return fill;
  const stops = isGradientFill(fill) && fill.stops.length >= 2
    ? fill.stops
    : [{ offset: 0, color: toSolid(fill) }, { offset: 1, color: WHITE }];
  return { kind: 'radial', center: [0.5, 0.5], radius: 0.5, stops };
}

/** Solid color or linear/radial gradient fill picker (#2293). */
export function PaintFillPicker({ label, value, onChange, tooltip, isDefault, onReset, fieldId }: PaintFillPickerProps) {
  const labels = useSandboxLabels();
  const mode: 'solid' | 'linear' | 'radial' = isGradientFill(value) ? value.kind : 'solid';

  const setMode = (next: string) => {
    if (next === 'solid') onChange(toSolid(value));
    else if (next === 'linear') onChange(toLinear(value));
    else onChange(toRadial(value));
  };

  if (!isGradientFill(value)) {
    return (
      <>
        <SelectInput
          variant="segmented"
          label={label}
          tooltip={tooltip}
          value={mode}
          options={[
            { value: 'solid', label: labels.fillModeSolid },
            { value: 'linear', label: labels.fillModeLinear },
            { value: 'radial', label: labels.fillModeRadial },
          ]}
          onChange={setMode}
          isDefault={isDefault}
          onReset={onReset}
        />
        <ColorPicker
          label={labels.fillSolidColor}
          value={value}
          onChange={onChange}
          isDefault={isDefault}
          onReset={onReset}
          fieldId={fieldId}
        />
      </>
    );
  }

  const updateGrad = (partial: Partial<GradientFill>) => {
    onChange({ ...value, ...partial } as GradientFill);
  };

  const updateStop = (index: number, patch: Partial<GradientFill['stops'][number]>) => {
    const stops = value.stops.map((s, i) => (i === index ? { ...s, ...patch } : s));
    updateGrad({ stops });
  };

  const addStop = () => {
    const last = value.stops[value.stops.length - 1];
    updateGrad({ stops: [...value.stops, { offset: 1, color: last?.color ?? WHITE }] });
  };

  const removeStop = (index: number) => {
    if (value.stops.length <= 2) return;
    updateGrad({ stops: value.stops.filter((_, i) => i !== index) });
  };

  return (
    <>
      <SelectInput
        variant="segmented"
        label={label}
        tooltip={tooltip}
        value={mode}
        options={[
          { value: 'solid', label: labels.fillModeSolid },
          { value: 'linear', label: labels.fillModeLinear },
          { value: 'radial', label: labels.fillModeRadial },
        ]}
        onChange={setMode}
        isDefault={isDefault}
        onReset={onReset}
      />
      <NestedGroup>
        {value.kind === 'linear' ? (
          <NumberInput
            label={labels.gradientAngle}
            value={value.angle ?? 180}
            onChange={(v) => updateGrad({ angle: v } as Partial<LinearGradientFill>)}
            min={0}
            max={360}
            step={15}
            suffix="°"
          />
        ) : (
          <NumberInput
            label={labels.gradientRadius}
            value={Math.round((value.radius ?? 0.5) * 100)}
            onChange={(v) => updateGrad({ radius: Math.max(0.01, v / 100) } as Partial<RadialGradientFill>)}
            min={1}
            max={200}
            step={5}
            suffix="%"
          />
        )}
        {value.stops.map((stop, idx) => (
          <div key={idx} className="flex flex-col gap-1 border-b pb-1.5" style={{ borderColor: 'var(--rule)' }}>
            <div className="flex items-center justify-between gap-1">
              <span className="text-[0.7rem] font-medium" style={{ color: 'var(--slate)' }}>
                {labels.gradientStop.replace('__n__', String(idx + 1))}
              </span>
              {value.stops.length > 2 && (
                <Button variant="ghost" size="xs" icon={<Trash2 size={11} aria-hidden="true" />} onClick={() => removeStop(idx)}>
                  {labels.headerFooterDelete}
                </Button>
              )}
            </div>
            <ColorPicker
              label={labels.fillSolidColor}
              value={stop.color}
              onChange={(color) => updateStop(idx, { color })}
              fieldId={fieldId ? `${fieldId}-stop-${idx}` : undefined}
            />
            <NumberInput
              label={labels.gradientStopOffset}
              value={Math.round(stop.offset * 100)}
              onChange={(v) => updateStop(idx, { offset: Math.max(0, Math.min(1, v / 100)) })}
              min={0}
              max={100}
              step={5}
              suffix="%"
            />
          </div>
        ))}
        <Button variant="outline" size="xs" icon={<Plus size={11} aria-hidden="true" />} onClick={addStop}>
          {labels.gradientAddStop}
        </Button>
      </NestedGroup>
    </>
  );
}
