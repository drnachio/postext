'use client';

// The JATS tab's problems (#2006): what the writer and its checks found in
// the file on screen, each a link to where it comes from — the line of
// the Markdown, or the field's line in the front matter — opening the Text
// panel there, as a Checks row does.

import { useState } from 'react';
import { ChevronRight } from '../../icons/index.js';
import type { JatsWarning } from 'postext/jats';
import { useSandboxDispatch, useSandboxLabels } from '../../context/SandboxContext.js';
import { Collapsible, cn } from '../../ui/index.js';
import type { JatsSourceTarget } from './warningTarget.js';

export function JatsProblems({ warnings, targets }: { warnings: readonly JatsWarning[]; targets: readonly (JatsSourceTarget | null)[] }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const [open, setOpen] = useState(true);
  if (warnings.length === 0) return null;
  const go = (t: JatsSourceTarget) => {
    dispatch({ type: 'SET_PANEL', payload: 'markdown' });
    dispatch({ type: 'SET_PENDING_EDITOR_FOCUS', payload: { chapterId: t.chapterId, anchor: t.start, head: t.end, selectWord: false } });
  };
  return (
    <Collapsible.Root open={open} onOpenChange={setOpen} className="flex max-h-[40%] min-h-0 shrink-0 flex-col border-t border-(--rule)" data-testid="jats-problems">
      <Collapsible.Trigger
        className={cn(
          'flex min-h-8 w-full shrink-0 cursor-pointer items-center gap-2 border-0 bg-(--background) px-3 py-1.5 text-start text-xs font-semibold text-(--foreground) pt-large:min-h-11',
          'hover:bg-(--surface) focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand)',
        )}
      >
        <ChevronRight size={13} aria-hidden="true" className="shrink-0 text-(--slate) rtl:-scale-x-100" style={{ transform: open ? 'rotate(90deg)' : undefined, transition: 'transform 200ms ease' }} />
        {labels.jatsProblems.replace('__count__', String(warnings.length))}
      </Collapsible.Trigger>
      <Collapsible.Panel className="min-h-0 overflow-y-auto bg-(--background)">
        <ul className="m-0 list-none p-0 pb-1.5">
          {warnings.map((w, i) => {
            const t = targets[i] ?? null;
            const where = t ? (t.field !== undefined ? `${labels.jatsFrontMatter}${t.field ? ` · ${t.field}` : ''}` : `${labels.warningsLineLabel} ${t.line}`) : w.path;
            const body = (
              <>
                <span className="min-w-0 flex-1" dir="auto" style={{ overflowWrap: 'anywhere' }}>{w.message}</span>
                {where && <span className="shrink-0 text-[10px] font-medium text-(--slate)" dir="ltr" style={{ fontVariantNumeric: 'tabular-nums' }}>{where}</span>}
              </>
            );
            return (
              <li key={i}>
                {t ? (
                  <button
                    type="button"
                    onClick={() => go(t)}
                    className="flex min-h-6 w-full cursor-pointer items-start gap-2 border-0 bg-transparent px-3 py-1 text-start text-xs text-(--foreground) hover:bg-(--surface) focus-visible:outline-2 focus-visible:-outline-offset-2 outline-(--brand) pt-large:min-h-11"
                  >
                    {body}
                  </button>
                ) : (
                  <div className="flex items-start gap-2 px-3 py-1 text-xs text-(--foreground)">{body}</div>
                )}
              </li>
            );
          })}
        </ul>
      </Collapsible.Panel>
    </Collapsible.Root>
  );
}
