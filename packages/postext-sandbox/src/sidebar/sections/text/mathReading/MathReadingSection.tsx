'use client';

// Formula reading (#1978): what a screen reader and a braille display get
// from the formula selected (on a page or round the editor's caret), with
// the book's `math.altText` and `math.speech` settings, and the book's
// formulas that have `math` warnings.

import { memo, useEffect, useMemo, useState, type ReactNode } from 'react';
import { Play, Square } from '../../../../icons/index.js';
import { resolveBrailleConfig, resolveMathConfig } from 'postext';
import { useSandboxLabels, useSandboxSelector } from '../../../../context/SandboxContext.js';
import { CollapsibleSection } from '../../../../controls/index.js';
import { defaultDocumentLocale } from '../../../../controls/language/hyphenation.js';
import { usePageSelection } from '../../../../selection/selectionStore.js';
import { Button } from '../../../../ui/index.js';
import { fill } from '../../../../print/fillTokens.js';
import type { SandboxLabels } from '../../../../types/index.js';
import { formulaAtOffset, formulaOfSelection, type PickedFormula } from './formulaAt.js';
import { readFormula, readingKey, type FormulaReading, type ReadingSettings } from './readFormula.js';
import { FormulaWarnings } from './FormulaWarnings.js';
import { useSpeak } from './useSpeak.js';
import { holdFormulaReading } from './readingOpen.js';

type Lead = 'caret' | 'page' | 'list';

/** The formula to read: the one picked last, on a page, in the editor or
 *  in the list of warnings. */
function usePickedFormula(): { formula: PickedFormula | null; pick: (f: PickedFormula) => void } {
  const markdown = useSandboxSelector((s) => s.markdown ?? '');
  const head = useSandboxSelector((s) => s.selection?.head ?? 0);
  const caret = useMemo(() => formulaAtOffset(markdown, head), [markdown, head]);
  const page = usePageSelection();
  const onPage = useMemo(() => (page && page.selection.origin === 'page' ? formulaOfSelection(page.doc, page.selection) : null), [page]);
  const caretKey = caret ? `${caret.start}|${caret.tex}` : '';
  const [lead, setLead] = useState<Lead>(onPage ? 'page' : 'caret');
  const [seenCaret, setSeenCaret] = useState(caretKey);
  const [seenPage, setSeenPage] = useState(page);
  const [picked, setPicked] = useState<PickedFormula | null>(null);
  // The caret moved to another formula, or a page selection was made.
  if (caretKey !== seenCaret) {
    setSeenCaret(caretKey);
    setLead('caret');
  }
  if (page !== seenPage) {
    setSeenPage(page);
    if (page) setLead('page');
  }
  const formula = lead === 'list' ? picked : lead === 'page' ? onPage ?? caret : caret ?? onPage ?? picked;
  return {
    formula,
    pick: (f) => {
      setPicked(f);
      setLead('list');
    },
  };
}

/** The settings readings follow: the book's maths and braille ones. */
function useReadingSettings(): ReadingSettings {
  const mathRaw = useSandboxSelector((s) => s.config.math);
  const brailleRaw = useSandboxSelector((s) => s.config.braille);
  const bookLocale = useSandboxSelector((s) => s.config.locale ?? s.config.bodyText?.hyphenation?.locale ?? defaultDocumentLocale(s.locale));
  return useMemo(() => {
    const math = resolveMathConfig(mathRaw);
    const braille = resolveBrailleConfig(brailleRaw, bookLocale);
    return {
      ...(math.macros ? { macros: math.macros } : {}),
      altText: math.altText,
      locale: math.speech.locale ?? bookLocale,
      style: math.speech.style,
      brailleCode: braille.code,
      brailleMath: braille.mathCode,
    };
  }, [mathRaw, brailleRaw, bookLocale]);
}

function Field({ label, children, aside }: { label: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <div className="mb-3">
      <div className="mb-1 flex min-h-6 items-center justify-between gap-2">
        <h5 className="text-[11px] font-semibold text-(--slate)">{label}</h5>
        {aside}
      </div>
      {children}
    </div>
  );
}

const NOTE = 'text-[11px] leading-4 text-(--slate)';

function brailleCodeName(labels: SandboxLabels, code: ReadingSettings['brailleCode']): string {
  return { ueb: labels.brailleCodeUeb, es: labels.brailleCodeEs, fr: labels.brailleCodeFr }[code];
}

function Reading({ formula, settings, reading, loading }: { formula: PickedFormula; settings: ReadingSettings; reading: FormulaReading | null; loading: boolean }) {
  const labels = useSandboxLabels();
  const { supported, speaking, speak, stop } = useSpeak();
  // A new formula stops the voice reading the last one.
  useEffect(() => stop, [formula.tex, stop]);
  const speech = reading?.speech;
  const style = settings.style === 'clearspeak' && speech?.status === 'ok' && speech.locale !== 'en' ? 'mathspeak' : settings.style;
  const styleName = style === 'clearspeak' ? 'ClearSpeak' : 'MathSpeak';

  return (
    <div aria-busy={loading || undefined}>
      <Field label={formula.display ? labels.mathReadingDisplay : labels.mathReadingInline}>
        <code dir="ltr" className="block overflow-x-auto rounded border border-(--rule) bg-(--surface) px-2 py-1 font-mono text-xs whitespace-pre-wrap break-all text-(--foreground)">
          {formula.tex}
        </code>
      </Field>
      {loading && !reading && <p className={NOTE} role="status">{labels.mathReadingLoading}</p>}
      {reading?.error && <p className={NOTE} role="status">{fill(labels.mathReadingError, { message: reading.error })}</p>}
      {reading && !reading.error && (
        <>
          <Field label={labels.mathReadingAltText}>
            <p className="text-xs text-(--foreground)">
              {settings.altText === 'none' ? labels.mathReadingAltTextNone : reading.altText}
            </p>
            <p className={NOTE}>
              {fill(labels.mathReadingAltTextSetting, { value: { tex: labels.mathAltTextTex, speech: labels.mathAltTextSpeech, none: labels.mathAltTextNone }[settings.altText] })}
            </p>
          </Field>
          <Field
            label={labels.mathReadingSpeech}
            aside={speech?.status === 'ok' && supported ? (
              <Button
                size="xs"
                variant="outline"
                icon={speaking ? <Square size={12} aria-hidden="true" /> : <Play size={12} aria-hidden="true" />}
                onClick={() => (speaking ? stop() : speak(speech.text, speech.locale))}
                aria-pressed={speaking}
              >
                {speaking ? labels.mathReadingStop : labels.mathReadingPlay}
              </Button>
            ) : undefined}
          >
            {speech?.status === 'ok' && (
              <>
                <p lang={speech.locale} className="text-xs text-(--foreground)">{speech.text}</p>
                <p className={NOTE}>{fill(labels.mathReadingSpeechStyle, { style: styleName, language: speech.locale })}</p>
                {!supported && <p className={NOTE}>{labels.mathReadingNoVoice}</p>}
              </>
            )}
            {speech?.status === 'unavailable' && <p className={NOTE}>{fill(labels.mathReadingSpeechUnavailable, { locale: speech.locale })}</p>}
            {speech?.status === 'failed' && <p className={NOTE}>{fill(labels.mathReadingSpeechFailed, { reason: speech.reason })}</p>}
          </Field>
          {reading.braille && (
            <Field label={labels.mathReadingBraille}>
              <p
                className="text-xl leading-7 tracking-wide break-all text-(--foreground)"
                aria-label={fill(labels.mathReadingBrailleCells, { count: [...reading.braille.cells].length })}
              >
                {reading.braille.cells}
              </p>
              <p className={NOTE}>
                {reading.braille.code === 'nemeth'
                  ? labels.mathReadingBrailleNemeth
                  : fill(labels.mathReadingBrailleTex, { code: brailleCodeName(labels, settings.brailleCode) })}
              </p>
              {reading.braille.fallback && <p className={NOTE}>{fill(labels.mathReadingBrailleFallback, { reason: reading.braille.fallback })}</p>}
            </Field>
          )}
          {reading.mathml && (
            <Field label={labels.mathReadingMathml}>
              <pre
                dir="ltr"
                tabIndex={0}
                aria-label={labels.mathReadingMathml}
                className="max-h-48 overflow-auto rounded border border-(--rule) bg-(--surface) px-2 py-1 font-mono text-[11px] leading-4 whitespace-pre-wrap break-all text-(--foreground) focus-visible:outline-2 focus-visible:outline-(--brand)"
              >
                {reading.mathml}
              </pre>
            </Field>
          )}
        </>
      )}
    </div>
  );
}

export const MathReadingSection = memo(function MathReadingSection() {
  const labels = useSandboxLabels();
  const settings = useReadingSettings();
  const { formula, pick } = usePickedFormula();
  const key = formula ? readingKey(formula.tex, formula.display, settings) : '';
  const [result, setResult] = useState<{ key: string; reading: FormulaReading | null } | null>(null);

  useEffect(() => {
    if (!formula) return;
    let live = true;
    readFormula(formula.tex, formula.display, settings)
      .then((reading) => { if (live) setResult({ key, reading }); })
      .catch((e: unknown) => {
        if (live) setResult({ key, reading: { mathml: null, error: e instanceof Error ? e.message : String(e), unsupported: [], unknownMacros: [], altText: '', speech: { status: 'failed', reason: '' }, braille: null } });
      });
    return () => { live = false; };
    // `key` carries the formula and the settings.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  const reading = result?.key === key ? result.reading : null;
  // On screen, it keeps the formulas picked on a page.
  useEffect(() => holdFormulaReading(), []);

  return (
    <CollapsibleSection title={labels.mathReadingSection} sectionId="mathReading">
      <p className={`${NOTE} mb-3`}>{labels.mathReadingIntro}</p>
      {formula
        ? <Reading formula={formula} settings={settings} reading={reading} loading={result?.key !== key} />
        : <p className={`${NOTE} mb-3`}>{labels.mathReadingEmpty}</p>}
      <FormulaWarnings onPick={pick} current={formula?.tex} />
    </CollapsibleSection>
  );
});
