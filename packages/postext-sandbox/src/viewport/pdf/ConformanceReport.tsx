'use client';

// The conformance report beside the PDF (#1996): the targets declared and
// written, what the writer changed (each with a link to its setting), the
// attachments, the XMP packet, the tagging, a few rules read here, and how
// to validate the book with veraPDF. Data in, no store: server-rendered in
// the tests.

import { useId, useState } from 'react';
import { AlertTriangle, CheckCircle2, ChevronRight, Copy, ExternalLink, Settings2, X } from '../../icons/index.js';
import type { SandboxLabels } from '../../types/index.js';
import { Button, Collapsible, IconButton, announce, cn } from '../../ui/index.js';
import { fill } from '../../print/fillTokens.js';
import { detailFor } from '../../sidebar/WarningsPanel/details.js';
import { titleFor } from '../../sidebar/WarningsPanel/titles.js';
import { formatBytes, targetName, type ConformanceCheckId, type ConformanceReportData } from './conformanceData.js';

export const VERAPDF_DEMO_URL = 'https://demo.verapdf.org/';

export interface ConformanceReportProps {
  data: ConformanceReportData;
  /** The file is still being read back. */
  reading: boolean;
  /** It could not be read back. */
  unreadable: boolean;
  stale: boolean;
  chapterOnly: boolean;
  labels: SandboxLabels;
  locale: string;
  onClose: () => void;
  /** Open the Design panel at a setting (a JSON pointer). */
  onOpenSetting: (pointer: string) => void;
}

const CHECK_LABEL: Record<ConformanceCheckId, keyof SandboxLabels> = {
  identification: 'pdfReportCheckIdentification',
  xmp: 'pdfReportCheckXmp',
  outputIntent: 'pdfReportCheckOutputIntent',
  fonts: 'pdfReportCheckFonts',
  tagged: 'pdfReportCheckTagged',
  lang: 'pdfReportCheckLang',
  title: 'pdfReportCheckTitle',
  figureAlt: 'pdfReportCheckFigureAlt',
  relationship: 'pdfReportCheckRelationship',
  encryption: 'pdfReportCheckEncryption',
};

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex flex-col gap-1">
      <h3 id={id} style={{ fontSize: 11, fontWeight: 600, textTransform: 'uppercase', letterSpacing: '0.05em', color: 'var(--slate)', margin: '4px 0 0' }}>{title}</h3>
      {children}
    </section>
  );
}

const muted = 'text-xs text-(--slate)';

export function ConformanceReport(props: ConformanceReportProps) {
  const { data, labels, locale } = props;
  const titleId = useId();
  const [xmpOpen, setXmpOpen] = useState(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(data.command);
      announce(labels.pdfReportCopied);
    } catch {
      // No clipboard (an insecure page): the command stays selectable.
    }
  };
  const s = data.structure;
  const roles = s ? Object.entries(s.roles).sort((a, b) => b[1] - a[1]).slice(0, 8) : [];

  return (
    <aside
      aria-labelledby={titleId}
      data-testid="pdf-conformance-report"
      className="flex h-full min-h-0 flex-col gap-3 overflow-y-auto border-s border-(--border) bg-(--background) text-(--foreground)"
      style={{ padding: 16, fontSize: 13, lineHeight: '19px' }}
    >
      <div className="flex items-start justify-between gap-2">
        <h2 id={titleId} style={{ fontSize: 15, lineHeight: '20px', fontWeight: 600, margin: '10px 0 0' }}>{labels.pdfReport}</h2>
        <IconButton label={labels.pdfReportClose} icon={<X size={14} aria-hidden="true" />} size={44} onClick={props.onClose} />
      </div>
      <p className={muted} style={{ margin: 0 }}>{labels.pdfReportIntro}</p>
      {props.stale && <p role="status" className="text-xs" style={{ margin: 0, color: 'var(--brand)' }}>{labels.pdfReportStale}</p>}
      {props.chapterOnly && <p className={muted} style={{ margin: 0 }}>{labels.pdfReportChapterOnly}</p>}

      <Section title={labels.pdfReportTargets}>
        <p style={{ margin: 0 }}>{fill(labels.pdfReportDeclared, { targets: data.declared.map(targetName).join(', ') })}</p>
        {props.reading ? (
          <p role="status" className={muted} style={{ margin: 0 }}>{labels.pdfReportReading}</p>
        ) : props.unreadable ? (
          <p role="status" className="text-xs" style={{ margin: 0, color: 'var(--destructive)' }}>{labels.pdfReportUnreadable}</p>
        ) : (
          <p style={{ margin: 0 }}>
            {fill(labels.pdfReportWritten, { targets: data.written.length ? data.written.join(', ') : labels.pdfReportNone })}
            {data.version && <span className={muted}> · PDF {data.version}</span>}
          </p>
        )}
      </Section>

      <Section title={labels.pdfReportChanges}>
        {data.changes.length === 0 ? (
          <p className={muted} style={{ margin: 0 }}>{labels.pdfReportNoChanges}</p>
        ) : (
          <ul style={{ listStyle: 'none', margin: 0, padding: 0 }}>
            {data.changes.map((c) => (
              <li key={`${c.payload.kind}-${'problem' in c.payload ? c.payload.problem : c.payload.value}`} className="flex items-start gap-2" style={{ padding: '4px 0' }}>
                <AlertTriangle size={14} aria-hidden="true" style={{ color: 'var(--brand)', flexShrink: 0, marginTop: 2 }} />
                <div className="min-w-0 flex-1">
                  <div style={{ fontWeight: 500 }}>{titleFor(c.payload, labels)}</div>
                  <div className={muted} style={{ overflowWrap: 'anywhere' }}>{detailFor(c.payload, labels)}</div>
                  <Button size="sm" variant="ghost" className="min-h-11 px-0" icon={<Settings2 size={12} aria-hidden="true" />} onClick={() => props.onOpenSetting(c.setting)}>
                    {fill(labels.pdfReportOpenSetting, { setting: c.setting.slice(1).replaceAll('/', '.') })}
                  </Button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </Section>

      <Section title={labels.pdfReportAttachments}>
        {data.attachments.length === 0 ? (
          <p className={muted} style={{ margin: 0 }}>{labels.pdfReportNoAttachments}</p>
        ) : (
          <ul style={{ listStyle: 'none', margin: 0, padding: 0 }}>
            {data.attachments.map((a) => (
              <li key={a.name} style={{ padding: '2px 0' }}>
                <span style={{ fontFamily: 'var(--font-mono, ui-monospace, monospace)', overflowWrap: 'anywhere' }}>{a.name}</span>
                <span className={muted}>{[formatBytes(a.size, locale), a.relationship, a.mimeType].filter(Boolean).map((p) => ` · ${p}`).join('')}</span>
              </li>
            ))}
          </ul>
        )}
      </Section>

      {s ? (
        <Section title={labels.pdfReportTagging}>
          <p style={{ margin: 0 }}>{fill(labels.pdfReportTaggingSummary, { count: s.elements, lang: data.lang ?? '—' })}</p>
          {roles.length > 0 && <p className={muted} style={{ margin: 0 }}>{roles.map(([r, n]) => `${r} ${n}`).join(' · ')}</p>}
          {s.figures > 0 && <p className={muted} style={{ margin: 0 }}>{fill(labels.pdfReportFigures, { alt: s.figuresWithAlt, count: s.figures })}</p>}
        </Section>
      ) : null}

      <Section title={labels.pdfReportMetadata}>
        {data.xmp ? (
          <Collapsible.Root open={xmpOpen} onOpenChange={setXmpOpen}>
            <Collapsible.Trigger
              className={cn(
                'flex min-h-11 w-full cursor-pointer items-center gap-2 rounded border-0 bg-transparent px-0 text-start text-(--foreground)',
                'hover:bg-(--surface) focus-visible:outline-2 outline-(--brand)',
              )}
            >
              <ChevronRight size={13} aria-hidden="true" className="shrink-0 text-(--slate) rtl:-scale-x-100" style={{ transform: xmpOpen ? 'rotate(90deg)' : undefined, transition: 'transform 200ms ease' }} />
              {labels.pdfReportShowXmp}
            </Collapsible.Trigger>
            <Collapsible.Panel data-postext-collapsible="">
              <pre
                dir="ltr"
                tabIndex={0}
                aria-label={labels.pdfReportMetadata}
                className="overflow-auto rounded border border-(--border) bg-(--surface)"
                style={{ fontFamily: 'var(--font-mono, ui-monospace, monospace)', fontSize: 11, lineHeight: '16px', padding: 8, margin: 0, maxHeight: 320, whiteSpace: 'pre' }}
              >
                {data.xmp}
              </pre>
            </Collapsible.Panel>
          </Collapsible.Root>
        ) : (
          <p className={muted} style={{ margin: 0 }}>{props.reading ? labels.pdfReportReading : labels.pdfReportNoXmp}</p>
        )}
      </Section>

      {data.checks.length > 0 && (
        <Section title={labels.pdfReportChecks}>
          <p className={muted} style={{ margin: 0 }}>{labels.pdfReportChecksNote}</p>
          <ul style={{ listStyle: 'none', margin: 0, padding: 0 }}>
            {data.checks.map((c) => {
              const Icon = c.ok ? CheckCircle2 : AlertTriangle;
              return (
                <li key={c.id} className="flex items-start gap-2" style={{ padding: '2px 0' }}>
                  <Icon size={14} aria-hidden="true" style={{ color: c.ok ? 'var(--success, #3f9f5f)' : 'var(--destructive)', flexShrink: 0, marginTop: 2 }} />
                  <span className="min-w-0 flex-1">
                    <span className="sr-only">{c.ok ? labels.pdfReportCheckPassed : labels.pdfReportCheckFailed}: </span>
                    {labels[CHECK_LABEL[c.id]] as string}
                    {c.detail && <span className={muted} style={{ overflowWrap: 'anywhere' }}> · {c.detail}</span>}
                  </span>
                </li>
              );
            })}
          </ul>
        </Section>
      )}

      <Section title={labels.pdfReportValidate}>
        <p className={muted} style={{ margin: 0 }}>{labels.pdfReportValidateIntro}</p>
        <code
          dir="ltr"
          className="block rounded border border-(--border) bg-(--surface)"
          style={{ fontFamily: 'var(--font-mono, ui-monospace, monospace)', fontSize: 12, padding: '6px 8px', overflowWrap: 'anywhere', userSelect: 'all' }}
        >
          {data.command}
        </code>
        <div className="flex flex-wrap gap-2">
          <Button size="sm" variant="outline" className="min-h-11" icon={<Copy size={12} aria-hidden="true" />} onClick={() => { void copy(); }}>{labels.pdfReportCopy}</Button>
          <a
            href={VERAPDF_DEMO_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex min-h-11 items-center gap-1.5 text-xs text-(--brand) underline focus-visible:outline-2 outline-(--brand)"
          >
            <ExternalLink size={12} aria-hidden="true" />
            {labels.pdfReportVeraPdf}
          </a>
        </div>
        <p className={muted} style={{ margin: 0 }}>{labels.pdfReportVeraPdfNote}</p>
      </Section>
    </aside>
  );
}
