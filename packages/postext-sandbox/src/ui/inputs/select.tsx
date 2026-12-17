'use client';

import type { ReactNode } from 'react';
import { Select as SelectPrimitive } from '@base-ui/react/select';
import { Check, ChevronsUpDown } from '../../icons/index.js';
import { cn } from '../cn.js';
import { usePortalContainer } from '../overlays/portal.js';
import { POPUP_SURFACE, POPUP_Z_INDEX } from '../layout/surface.js';

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
  /** Second line in the list: what the choice does, in plain words. */
  description?: string;
  /** Small leading glyph (a sized lucide icon or an inline SVG). */
  icon?: ReactNode;
  /** Listed greyed out and not chosen (its description says why). */
  disabled?: boolean;
  /** The heading of the group it is listed under (the options of one
   *  group follow each other): the writing system of a language. */
  group?: string;
}

export interface SelectProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  options: readonly SelectOption<T>[];
  /** id of the visible label (the field row's label). */
  ariaLabelledBy?: string;
  ariaDescribedBy?: string;
  /** Fallback accessible name when there is no visible label. */
  ariaLabel?: string;
  id?: string;
  /** The value equals the default: rendered in the muted colour. */
  muted?: boolean;
  disabled?: boolean;
  className?: string;
  size?: 'md' | 'sm';
  /** `bare`: no frame of its own, for a select set inside another
   *  control's frame (the unit of a length field). */
  variant?: 'outline' | 'bare';
}

/** Dropdown built on Base UI's Select (the primitive shadcn's `base-nova`
 *  style uses): keyboard typeahead, arrow keys, Home/End, proper listbox
 *  semantics, and options that can carry a one-line explanation. */
export function Select<T extends string>({
  value,
  onValueChange,
  options,
  ariaLabelledBy,
  ariaDescribedBy,
  ariaLabel,
  id,
  muted,
  disabled,
  className,
  size = 'md',
  variant = 'outline',
}: SelectProps<T>) {
  const portalContainer = usePortalContainer();
  const items = options.map((o) => ({ value: o.value, label: o.label }));
  const selected = options.find((o) => o.value === value);
  const hasDescriptions = options.some((o) => o.description);
  const renderItem = (o: SelectOption<T>) => (
    <SelectPrimitive.Item
      key={o.value}
      value={o.value}
      disabled={o.disabled}
      className={cn(
        'grid pt-large:min-h-11 cursor-default grid-cols-[14px_1fr] content-center items-start gap-x-1.5 rounded px-1.5 py-1 pt-large:py-1.5 outline-none select-none',
        'data-highlighted:bg-(--surface-2,var(--background))',
        'data-disabled:opacity-50',
        'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-(--brand)',
      )}
    >
      <SelectPrimitive.ItemIndicator className="col-start-1 mt-[2px] text-(--brand)">
        <Check size={12} aria-hidden="true" />
      </SelectPrimitive.ItemIndicator>
      <span className="col-start-2 flex min-w-0 flex-col">
        <span className="flex items-center gap-1.5 text-xs">
          {o.icon && <span aria-hidden="true" className="inline-flex shrink-0">{o.icon}</span>}
          <SelectPrimitive.ItemText>{o.label}</SelectPrimitive.ItemText>
        </span>
        {o.description && (
          <span className="text-[0.66rem] leading-[1.35] text-(--slate)">{o.description}</span>
        )}
      </span>
    </SelectPrimitive.Item>
  );
  return (
    <SelectPrimitive.Root
      items={items}
      value={value}
      onValueChange={(v) => { if (v !== null) onValueChange(v as T); }}
      disabled={disabled}
    >
      <SelectPrimitive.Trigger
        id={id}
        aria-labelledby={ariaLabelledBy}
        aria-describedby={ariaDescribedBy}
        aria-label={ariaLabelledBy ? undefined : ariaLabel}
        className={cn(
          'inline-flex min-w-0 cursor-pointer items-center justify-between text-start transition-colors select-none',
          variant === 'bare'
            ? 'gap-0.5 border-0 bg-transparent hover:bg-(--surface-2,var(--background)) focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)'
            : 'gap-1.5 rounded-md border bg-(--surface) border-(--pt-control-border) hover:border-(--slate) focus-visible:outline-2 focus-visible:outline-offset-0 outline-(--brand) data-popup-open:border-(--brand)',
          'disabled:cursor-default disabled:opacity-50',
          size === 'sm' ? 'h-6 pe-1 ps-1.5 pt-large:h-11 pt-large:pe-1.5 pt-large:ps-2 text-[0.66rem]' : 'h-7 pe-1.5 ps-2 pt-large:h-11 pt-large:pe-2 pt-large:ps-2.5 text-xs',
          muted ? 'text-(--slate)' : 'text-(--foreground)',
          className,
        )}
      >
        <span className="flex min-w-0 items-center gap-1.5">
          {selected?.icon && <span aria-hidden="true" className="inline-flex shrink-0">{selected.icon}</span>}
          <SelectPrimitive.Value className="min-w-0 truncate" />
        </span>
        <SelectPrimitive.Icon className="inline-flex shrink-0 text-(--slate)">
          <ChevronsUpDown size={12} aria-hidden="true" />
        </SelectPrimitive.Icon>
      </SelectPrimitive.Trigger>
      <SelectPrimitive.Portal container={portalContainer}>
        <SelectPrimitive.Positioner
          sideOffset={4}
          alignItemWithTrigger={!hasDescriptions}
          collisionPadding={8}
          style={{ zIndex: POPUP_Z_INDEX, outline: 'none' }}
        >
          <SelectPrimitive.Popup
            data-postext-popup=""
            className="min-w-(--anchor-width) overflow-hidden"
            style={{ ...POPUP_SURFACE, padding: 0, maxWidth: hasDescriptions ? 300 : 260 }}
          >
            <SelectPrimitive.List className="max-h-(--available-height) overflow-y-auto p-1 outline-none">
              {groupsOf(options).map(({ group, items }, g) => (group === undefined ? items.map(renderItem) : (
                <SelectPrimitive.Group key={`${group}-${g}`}>
                  <SelectPrimitive.GroupLabel className="px-1.5 pb-0.5 pt-1.5 text-[0.62rem] font-medium uppercase tracking-wide text-(--slate) select-none">{group}</SelectPrimitive.GroupLabel>
                  {items.map(renderItem)}
                </SelectPrimitive.Group>
              )))}
            </SelectPrimitive.List>
          </SelectPrimitive.Popup>
        </SelectPrimitive.Positioner>
      </SelectPrimitive.Portal>
    </SelectPrimitive.Root>
  );
}

/** Consecutive options of one group, in order (an option with no group
 *  makes a run of its own kind). */
function groupsOf<T extends string>(options: readonly SelectOption<T>[]): { group?: string; items: SelectOption<T>[] }[] {
  const runs: { group?: string; items: SelectOption<T>[] }[] = [];
  for (const o of options) {
    const last = runs[runs.length - 1];
    if (last && last.group === o.group) last.items.push(o);
    else runs.push({ group: o.group, items: [o] });
  }
  return runs;
}
