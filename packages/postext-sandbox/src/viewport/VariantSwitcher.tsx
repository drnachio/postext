'use client';

// The version of the book the previews show (#1960), in the bar above
// them, for a book that declares axes: one of its variants, the axes'
// defaults, or a value picked per axis. The choice is written to
// `conditions.active` as any other design change (undone like one). The
// review switch (#1983) shows every version at once, marked, with a legend
// of the axes' colours (`conditions.review`).
import { useRef, useState } from 'react';
import { ChevronDown, GitBranch } from '../icons/index.js';
import type { ConditionsConfig, ConditionValues } from 'postext';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector } from '../context/SandboxContext.js';
import { reviewAxisColor } from 'postext';
import { Popover, Select, Switch } from '../ui/index.js';
import { activeChoice, conditionsPatch, setAxisValue, setReview, valueLabel } from '../sidebar/sections/text/conditions/conditionsEdit.js';
import { ReviewLegend } from '../sidebar/sections/text/conditions/ReviewLegend.js';

const CUSTOM = '\u0000custom';
const DEFAULTS = '\u0000defaults';
const UNSET = '\u0000unset';

export function VariantSwitcher({ icons = false }: { icons?: boolean }) {
  const dispatch = useSandboxDispatch();
  const labels = useSandboxLabels();
  const conditions = useSandboxSelector((s) => s.config.conditions);
  const [open, setOpen] = useState(false);
  const [customPicked, setCustomPicked] = useState(false);
  const anchorRef = useRef<HTMLButtonElement | null>(null);
  const axes = conditions?.axes ?? {};
  const axisNames = Object.keys(axes);
  if (!conditions || axisNames.length === 0) return null;
  const variants = conditions.variants ?? {};
  const choice = activeChoice(conditions);
  const value = choice.kind === 'variant' ? choice.name : choice.kind === 'custom' || customPicked ? CUSTOM : DEFAULTS;
  const review = conditions.review === true;
  const shown = review ? labels.conditionsReview : choice.kind === 'variant' ? choice.name : value === CUSTOM ? labels.conditionsActiveCustom : labels.conditionsActiveDefaults;
  const customValues: ConditionValues = choice.kind === 'custom' ? choice.values : {};

  const write = (active: ConditionsConfig['active']) => {
    const next: ConditionsConfig = { ...conditions, active };
    if (active === undefined) delete next.active;
    dispatch({ type: 'UPDATE_CONFIG', payload: conditionsPatch(next) });
  };
  const pick = (v: string) => {
    setCustomPicked(v === CUSTOM);
    if (v === DEFAULTS) write(undefined);
    else if (v === CUSTOM) write(choice.kind === 'variant' ? { ...variants[choice.name] } : choice.kind === 'custom' ? choice.values : undefined);
    else write(v);
  };
  const title = `${labels.variantSwitcher}: ${shown}`;

  return (
    <>
      <button
        ref={anchorRef}
        type="button"
        onClick={() => setOpen((o) => !o)}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-label={title}
        title={`${title}. ${labels.variantSwitcherHint}`}
        className="inline-flex h-6 max-w-40 min-w-0 cursor-pointer items-center gap-1 rounded-md px-1.5 text-[0.68rem] text-(--foreground) hover:bg-(--surface) focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand) pt-large:h-11"
      >
        <GitBranch size={13} aria-hidden="true" className="shrink-0" style={{ color: review ? 'var(--brand)' : 'var(--slate)' }} />
        {review && (
          <span aria-hidden="true" className="flex shrink-0 gap-px">
            {axisNames.map((name) => <span key={name} className="inline-block h-2.5 w-1 rounded-sm" style={{ background: reviewAxisColor(name, axes) }} />)}
          </span>
        )}
        {!icons && <span dir="auto" className="truncate">{shown}</span>}
        <ChevronDown size={11} aria-hidden="true" className="shrink-0" style={{ color: 'var(--slate)' }} />
      </button>
      <Popover open={open} onOpenChange={setOpen} anchor={anchorRef} side="bottom" align="start" width={260} ariaLabel={labels.variantSwitcher}>
        <p className="mb-2 text-xs" style={{ color: 'var(--slate)' }}>{labels.variantSwitcherHint}</p>
        <Select
          ariaLabel={labels.variantSwitcher}
          value={value}
          onValueChange={pick}
          size="sm"
          className="w-full"
          options={[
            { value: DEFAULTS, label: labels.conditionsActiveDefaults },
            ...Object.keys(variants).map((v) => ({ value: v, label: v })),
            { value: CUSTOM, label: labels.conditionsActiveCustom },
          ]}
        />
        <label className="mt-2 flex items-center justify-between gap-2 text-[0.68rem]" style={{ color: 'var(--foreground)' }} title={labels.conditionsReviewHint}>
          <span>{labels.conditionsReview}</span>
          <Switch ariaLabel={labels.conditionsReview} checked={review} onCheckedChange={(on) => dispatch({ type: 'UPDATE_CONFIG', payload: conditionsPatch(setReview(conditions, on)) })} />
        </label>
        {review && <ReviewLegend axes={axes} />}
        {value === CUSTOM && (
          <div className="mt-2 flex flex-col gap-1.5">
            {axisNames.map((name) => {
              const axis = axes[name]!;
              return (
                <label key={name} className="flex items-center justify-between gap-2 text-[0.68rem]" style={{ color: 'var(--foreground)' }}>
                  <span dir="auto" className="truncate">{axis.label || name}</span>
                  <Select
                    ariaLabel={axis.label || name}
                    value={customValues[name] ?? UNSET}
                    onValueChange={(v) => write(setAxisValue(customValues, name, v === UNSET ? undefined : v))}
                    size="sm"
                    options={[
                      { value: UNSET, label: labels.conditionsUnset },
                      ...(axis.values ?? []).map((v) => ({ value: v, label: valueLabel(axis, v) })),
                    ]}
                  />
                </label>
              );
            })}
          </div>
        )}
      </Popover>
    </>
  );
}
