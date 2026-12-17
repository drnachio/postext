'use client';

import { useState } from 'react';
import { Plus, Trash2 } from '../../../icons/index.js';
import { DEFAULT_MATH_CONFIG } from 'postext';
import type { MathConfig, MathOutputMode, ResolvedMathConfig } from 'postext';
import { useSandboxLabels, useSandboxSelector } from '../../../context/SandboxContext.js';
import { NestedGroup, SelectInput, TextInput } from '../../../controls/index.js';
import { FieldRow } from '../../../controls/FieldRow.js';
import { defaultDocumentLocale } from '../../../controls/language/hyphenation.js';
import { Button, IconButton } from '../../../ui/index.js';
import { SearchScope } from '../../search/SearchScope.js';

/**
 * Accessible maths (#1959): the book's TeX macros, how formulas are
 * written in the HTML and EPUB outputs, and the text that names them.
 */

const D = DEFAULT_MATH_CONFIG;

type SpeechConfig = NonNullable<MathConfig['speech']>;

interface MathAccessFieldsProps {
  math: ResolvedMathConfig;
  raw: MathConfig | undefined;
  updateMath: (partial: Partial<MathConfig>) => void;
  resetField: (field: keyof MathConfig) => void;
}

export function MathAccessFields({ math, raw, updateMath, resetField }: MathAccessFieldsProps) {
  const labels = useSandboxLabels();
  const bookLocale = useSandboxSelector((s) => s.config.locale ?? s.config.bodyText?.hyphenation?.locale ?? defaultDocumentLocale(s.locale));

  const outputOptions = [
    { value: 'mathml+svg', label: labels.mathOutputBoth },
    { value: 'mathml', label: labels.mathOutputMathml },
    { value: 'svg', label: labels.mathOutputSvg },
  ];
  const outputRaw = raw?.output;
  const setOutput = (key: 'html' | 'epub', value: MathOutputMode) => updateMath({ output: { ...outputRaw, [key]: value } });
  const resetOutput = (key: 'html' | 'epub') => {
    if (!outputRaw) return;
    const next = { ...outputRaw };
    delete next[key];
    if (Object.keys(next).length === 0) resetField('output');
    else updateMath({ output: next });
  };

  const speechRaw = raw?.speech;
  const setSpeech = (partial: Partial<SpeechConfig>) => updateMath({ speech: { ...speechRaw, ...partial } });
  const resetSpeechField = (field: keyof SpeechConfig) => {
    if (!speechRaw) return;
    const next = { ...speechRaw };
    delete next[field];
    if (Object.keys(next).length === 0) resetField('speech');
    else updateMath({ speech: next });
  };

  return (
    <>
      <MathMacrosField
        macros={raw?.macros}
        onChange={(next) => (next === undefined ? resetField('macros') : updateMath({ macros: next }))}
      />
      <SelectInput
        label={labels.mathOutputHtml}
        value={math.output.html}
        options={outputOptions}
        onChange={(v) => setOutput('html', v as MathOutputMode)}
        tooltip={labels.mathOutputHtmlTooltip}
        isDefault={outputRaw?.html === undefined}
        onReset={() => resetOutput('html')}
      />
      <SelectInput
        label={labels.mathOutputEpub}
        value={math.output.epub}
        options={outputOptions}
        onChange={(v) => setOutput('epub', v as MathOutputMode)}
        tooltip={labels.mathOutputEpubTooltip}
        isDefault={outputRaw?.epub === undefined}
        onReset={() => resetOutput('epub')}
      />
      <SelectInput
        label={labels.mathAltText}
        value={math.altText}
        variant="segmented"
        options={[
          { value: 'tex', label: labels.mathAltTextTex },
          { value: 'speech', label: labels.mathAltTextSpeech },
          { value: 'none', label: labels.mathAltTextNone },
        ]}
        onChange={(v) => updateMath({ altText: v as ResolvedMathConfig['altText'] })}
        tooltip={labels.mathAltTextTooltip}
        isDefault={math.altText === D.altText}
        onReset={() => resetField('altText')}
      />
      {math.altText === 'speech' && (
        <NestedGroup>
          <SelectInput
            label={labels.mathSpeechStyle}
            value={math.speech.style}
            variant="segmented"
            options={[
              { value: 'clearspeak', label: 'ClearSpeak' },
              { value: 'mathspeak', label: 'MathSpeak' },
            ]}
            onChange={(v) => setSpeech({ style: v as SpeechConfig['style'] })}
            tooltip={labels.mathSpeechStyleTooltip}
            isDefault={speechRaw?.style === undefined}
            onReset={() => resetSpeechField('style')}
          />
          <TextInput
            label={labels.mathSpeechLocale}
            value={math.speech.locale ?? ''}
            onChange={(v) => (v.trim() === '' ? resetSpeechField('locale') : setSpeech({ locale: v.trim() }))}
            placeholder={bookLocale}
            widthCh={10}
            tooltip={labels.mathSpeechLocaleTooltip}
            isDefault={speechRaw?.locale === undefined}
            onReset={() => resetSpeechField('locale')}
          />
        </NestedGroup>
      )}
    </>
  );
}

interface MacroRow {
  name: string;
  body: string;
}

function rowsOf(macros: Record<string, string> | undefined): MacroRow[] {
  return Object.entries(macros ?? {}).map(([name, body]) => ({ name, body }));
}

/** The macros the rows define: a name written with its backslash is
 *  stored without it; rows with no name are left out. */
function macrosOf(rows: readonly MacroRow[]): Record<string, string> {
  const out: Record<string, string> = {};
  for (const row of rows) {
    const name = row.name.trim().replace(/^\\/, '');
    if (name !== '') out[name] = row.body;
  }
  return out;
}

function sameMacros(a: Record<string, string>, b: Record<string, string>): boolean {
  const ka = Object.keys(a);
  return ka.length === Object.keys(b).length && ka.every((k, i) => Object.keys(b)[i] === k && b[k] === a[k]);
}

/** The book's TeX macros as rows of name and replacement. A row being
 *  written keeps its place while its name is still empty. */
function MathMacrosField({ macros, onChange }: { macros: Record<string, string> | undefined; onChange: (next: Record<string, string> | undefined) => void }) {
  const labels = useSandboxLabels();
  const [rows, setRows] = useState<MacroRow[]>(() => rowsOf(macros));
  const [seen, setSeen] = useState(macros);
  // Changed from outside (reset, undo, another preset): read it again.
  if (macros !== seen) {
    setSeen(macros);
    if (!sameMacros(macrosOf(rows), macros ?? {})) setRows(rowsOf(macros));
  }

  const write = (next: MacroRow[]) => {
    setRows(next);
    const record = macrosOf(next);
    if (!sameMacros(record, macros ?? {})) onChange(Object.keys(record).length > 0 ? record : undefined);
  };
  const update = (i: number, partial: Partial<MacroRow>) => write(rows.map((r, k) => (k === i ? { ...r, ...partial } : r)));

  return (
    <>
      <FieldRow
        stacked
        label={labels.mathMacros}
        tooltip={labels.mathMacrosTooltip}
        isDefault={macros === undefined}
        onReset={() => {
          setRows([]);
          onChange(undefined);
        }}
      >
        <Button variant="outline" size="xs" icon={<Plus size={12} />} onClick={() => setRows([...rows, { name: '', body: '' }])}>
          {labels.mathMacrosAdd}
        </Button>
      </FieldRow>
      {rows.map((row, i) => {
        const shown = row.name.trim() === '' ? '' : `\\${row.name.trim().replace(/^\\/, '')}`;
        return (
          <SearchScope
            // Macros are renamed in place: their row names them.
            key={i}
            title={`${labels.mathMacros} ${shown}`}
            overridden
          >
            <div className="@container mb-2 ms-1 rounded border border-(--rule) p-2">
              <div className="mb-1 flex items-center justify-between gap-1">
                <span className="text-xs font-medium text-(--foreground)" dir="ltr">{shown || labels.mathMacrosAdd}</span>
                <IconButton
                  label={labels.mathMacroRemove.replace('__name__', shown)}
                  icon={<Trash2 size={13} />}
                  destructive
                  onClick={() => write(rows.filter((_, k) => k !== i))}
                />
              </div>
              <TextInput label={labels.mathMacroName} value={row.name} onChange={(v) => update(i, { name: v })} placeholder="R" />
              <TextInput label={labels.mathMacroBody} value={row.body} onChange={(v) => update(i, { body: v })} placeholder="\mathbb{R}" />
            </div>
          </SearchScope>
        );
      })}
    </>
  );
}
