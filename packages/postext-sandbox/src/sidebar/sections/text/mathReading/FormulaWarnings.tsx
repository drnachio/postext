'use client';

// The book's formulas with `math` warnings (#1978): a row reads the
// formula in the panel, its button shows it in the text. The warnings of
// the whole book (speech asked for in a language the engine does not
// speak, or an engine that could not start) are notes above the list.

import { FileCode, Sigma } from '../../../../icons/index.js';
import { useSandboxDispatch, useSandboxLabels, useSandboxSelector, useSandboxWarnings } from '../../../../context/SandboxContext.js';
import { IconButton, ListRow } from '../../../../ui/index.js';
import { mathDetail } from '../../../WarningsPanel/diagramMathDetails.js';
import { fill } from '../../../../print/fillTokens.js';
import type { Warning } from '../../../../warnings/types.js';
import type { PickedFormula } from './formulaAt.js';

type MathWarning = Warning & { payload: Extract<Warning['payload'], { kind: 'math' }> };

const isMath = (w: Warning): w is MathWarning => w.payload.kind === 'math';

export function FormulaWarnings({ onPick, current }: { onPick: (f: PickedFormula) => void; current?: string }) {
  const labels = useSandboxLabels();
  const dispatch = useSandboxDispatch();
  const multiChapter = useSandboxSelector((s) => (s.chapters?.length ?? 0) > 1);
  const warnings = useSandboxWarnings().filter(isMath);
  const book = warnings.filter((w) => w.payload.text === undefined);
  const formulas = warnings.filter((w) => w.payload.text !== undefined);

  const showInText = (w: MathWarning) => {
    if (w.sourceStart === undefined) return;
    const anchor = w.chapterStart ?? w.sourceStart;
    const head = w.chapterEnd ?? w.sourceEnd ?? anchor;
    dispatch({ type: 'SET_PANEL', payload: 'markdown' });
    dispatch({ type: 'SET_PENDING_EDITOR_FOCUS', payload: { chapterId: w.chapterId, anchor, head, selectWord: false } });
  };

  return (
    <section aria-labelledby="math-reading-warnings" className="mt-4 border-t border-(--rule) pt-3">
      <h5 id="math-reading-warnings" className="mb-1 text-[11px] font-semibold text-(--slate)">
        {formulas.length > 0 ? fill(labels.mathReadingWarningsCount, { count: formulas.length }) : labels.mathReadingWarnings}
      </h5>
      {book.map((w) => (
        <p key={w.id} className="mb-2 text-[11px] leading-4 text-(--foreground)">{mathDetail(w.payload, labels)}</p>
      ))}
      {formulas.length === 0
        ? <p className="text-[11px] leading-4 text-(--slate)">{labels.mathReadingNoWarnings}</p>
        : (
          <ul className="-mx-2">
            {formulas.map((w) => {
              const tex = w.payload.text!;
              const line = w.chapterLine ?? w.line;
              const where = [
                multiChapter && w.chapterIndex !== undefined ? labels.warningsChapterLabel.replace('__n__', String(w.chapterIndex + 1)) : null,
                line !== undefined ? `${labels.warningsLineLabel} ${line}` : null,
              ].filter(Boolean).join(' · ');
              return (
                <li key={w.id}>
                  <ListRow
                    selected={current === tex}
                    onSelect={() => onPick({ tex, display: false })}
                    ariaLabel={fill(labels.mathReadingInspect, { tex })}
                    alignTop
                    leading={<Sigma size={14} aria-hidden="true" style={{ color: 'var(--brand)', marginTop: 1 }} />}
                    title={<span dir="ltr" className="font-mono">{tex}</span>}
                    subtitle={mathDetail(w.payload, labels)}
                    tags={where ? <span className="ms-auto shrink-0 text-[10px] font-medium text-(--slate)" style={{ fontVariantNumeric: 'tabular-nums' }}>{where}</span> : undefined}
                    actions={w.sourceStart !== undefined ? (
                      <IconButton label={labels.mathReadingShowInText} icon={<FileCode size={13} aria-hidden="true" />} onClick={() => showInText(w)} />
                    ) : undefined}
                    className="mx-2 my-0.5"
                  />
                </li>
              );
            })}
          </ul>
        )}
    </section>
  );
}
