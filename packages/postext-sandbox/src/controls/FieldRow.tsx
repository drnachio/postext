'use client';

import { forwardRef, useContext, useId, useMemo, useState, type ReactNode } from 'react';
import { CircleHelp } from '../icons/index.js';
import { cn } from '../ui/cn.js';
import { HighlightedText } from '../ui/highlight.js';
import { Tooltip } from '../ui/overlays/tooltip.js';
import { useSandboxLabels } from '../context/SandboxContext.js';
import { useFieldMatch } from '../sidebar/search/MatchScope.js';
import { normalizeText } from '../sidebar/search/normalize.js';
import { FieldIdsContext, ShowingDefaultsContext, useHelpMode, type FieldIds } from './fieldContext.js';
import { ResetButton } from './inputs/ResetButton.js';
import { FieldLayerContext, LayerChip, LayerDot, fieldLayerOf, layerText } from './fieldLayer.js';
import { Link2 } from '../icons/index.js';

export interface FieldRowProps {
  label: string;
  /** Plain-language explanation. Reachable by screen readers as the
   *  control's description; sighted users expand it with the ? button. */
  tooltip?: string;
  /** Value equals the engine default: label stays muted, no reset button. */
  isDefault?: boolean;
  onReset?: () => void;
  /** Label above the control instead of beside it (wide inputs). */
  stacked?: boolean;
  /** Hint under the control (a stacked one, or any row). */
  hint?: ReactNode;
  /** Extra words the settings search should match (units, aliases). */
  extraTerms?: string[];
  /** id of the control when the caller renders its own input. */
  htmlFor?: string;
  className?: string;
  children: ReactNode;
}

/** The one field row used by every settings control: label (with a dot
 *  when the value was changed) and an optional help toggle on the left,
 *  reset + control on the right. The control is named by the label and
 *  described by the help text through `FieldIdsContext`. The row takes part
 *  in the settings search (renders nothing when filtered out, highlights hits)
 *  and forwards its ref so popovers can anchor to the whole row. */
export const FieldRow = forwardRef<HTMLDivElement, FieldRowProps>(function FieldRow(
  { label, tooltip, isDefault, onReset, stacked, hint, extraTerms, htmlFor, className, children },
  ref,
) {
  const labels = useSandboxLabels();
  const extra = extraTerms?.join(' ') ?? '';
  const haystack = useMemo(
    () => normalizeText(`${label} ${tooltip ?? ''} ${extra}`),
    [label, tooltip, extra],
  );
  const showingDefaults = useContext(ShowingDefaultsContext);
  const modified = isDefault === false && !showingDefaults;
  const { visible, tokens } = useFieldMatch(haystack, modified);
  const showReset = !isDefault && !!onReset && !showingDefaults;
  // A book in several languages: whose value this is (#1209).
  const layerCtx = useContext(FieldLayerContext);

  const autoId = useId();
  const ids = useMemo<FieldIds>(() => ({
    controlId: htmlFor ?? `${autoId}-control`,
    labelId: `${autoId}-label`,
    descriptionId: tooltip ? `${autoId}-help` : undefined,
  }), [autoId, htmlFor, tooltip]);

  const helpMode = useHelpMode();
  const [helpToggle, setHelpToggle] = useState<boolean | null>(null);
  const helpOpen = helpToggle ?? helpMode;

  // Filtered out by the settings search: the row still reports itself (the
  // hook above) but renders nothing, so a search over thousands of rows
  // does not build their controls just to hide them.
  if (!visible) return null;

  const layer = showingDefaults ? null : fieldLayerOf(layerCtx, onReset, isDefault);
  const layerSays = layerText(layer, labels, layerCtx);
  // A value of this language's own goes back to the general one; a
  // general value read here goes to this language's default.
  const resetButton = layer?.kind === 'own'
    ? <ResetButton onClick={() => layerCtx!.useGeneral(layer.paths)} label={labels.configLayerUseGeneral} icon={<Link2 size={11} />} />
    : <ResetButton onClick={onReset!} {...(layer?.kind === 'general' ? { label: labels.configLayerResetHere.replace('__language__', layerCtx!.languageName(layerCtx!.locale)) } : {})} />;

  const labelEl = (
    <label
      id={ids.labelId}
      htmlFor={ids.controlId}
      className={cn(
        'min-w-0 text-xs leading-[1.3] [text-wrap:pretty]',
        modified ? 'text-(--foreground)' : 'text-(--slate)',
      )}
    >
      {modified && <LayerDot state={layer} />}
      <HighlightedText text={label} tokens={tokens} />
      {modified && <span className="sr-only"> ({layerSays ?? labels.settingsModifiedField})</span>}
    </label>
  );

  const helpButton = tooltip ? (
    <Tooltip content={tooltip} side="inline-end">
      <button
        type="button"
        aria-label={labels.fieldHelp.replace('__label__', label)}
        aria-expanded={helpOpen}
        aria-controls={ids.descriptionId}
        onClick={() => setHelpToggle(!helpOpen)}
        className={cn(
          // With large targets on, a 44×44 target (WCAG 2.5.5) around the 12px icon; the
          // negative margins keep the label line from growing with it.
          'relative inline-flex h-4 w-4 shrink-0 cursor-pointer items-center justify-center rounded-full transition-[color,opacity] after:absolute after:-inset-2 pt-large:-my-2.5 pt-large:-ms-2.5 pt-large:h-11 pt-large:w-11 pt-large:rounded-md pt-large:after:hidden',
          'focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)',
          helpOpen ? 'text-(--brand)' : 'text-(--slate) hover:text-(--foreground)',
        )}
      >
        <CircleHelp size={12} aria-hidden="true" />
      </button>
    </Tooltip>
  ) : null;

  return (
    <FieldIdsContext value={ids}>
      <div
        ref={ref}
        data-field-row=""
        className={cn('group/field -mx-1.5 mb-0.5 flex flex-col rounded-md px-1.5 py-0.5 transition-colors hover:bg-(--pt-row-hover)', className)}
      >
        {/* Side by side when the row is wide enough; label above the
            control in a narrow panel or a deeply nested group. */}
        <div
          className={cn(
            'flex gap-1',
            stacked
              ? 'flex-col items-stretch'
              : 'min-h-7 pt-large:min-h-11 flex-col items-start @[260px]:flex-row @[260px]:items-center @[260px]:justify-between @[260px]:gap-2',
          )}
        >
          <div className={cn('relative flex min-w-0 items-center gap-1', stacked ? 'justify-between' : 'w-full @[260px]:w-auto @[260px]:flex-1')}>
            <span className="flex min-w-0 items-center gap-1">
              {labelEl}
              {/* An open explanation keeps its button beside the label. */}
              {helpOpen && helpButton}
              <LayerChip state={layer} />
            </span>
            {/* Help and reset: out of sight until the pointer is on the
                row or the focus inside it (see `.pt-row-actions`). */}
            {((!helpOpen && helpButton) || showReset) && (
              <span className="pt-row-actions">
                {!helpOpen && helpButton}
                {showReset && resetButton}
              </span>
            )}
          </div>
          <div className={cn('flex items-center gap-1', stacked ? 'w-full min-w-0' : 'shrink-0 self-end @[260px]:self-auto')}>
            {children}
          </div>
        </div>
        {hint && (
          <div className="mt-1 text-[0.66rem] leading-[1.35] text-(--slate)">{hint}</div>
        )}
        {tooltip && (
          <p
            id={ids.descriptionId}
            className={helpOpen
              ? 'mt-1 mb-1 rounded-md bg-(--surface) px-2 py-1.5 text-[0.68rem] leading-[1.4] text-(--slate) [text-wrap:pretty]'
              : 'sr-only'}
          >
            {tooltip}
          </p>
        )}
      </div>
    </FieldIdsContext>
  );
});
