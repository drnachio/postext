'use client';

// The JATS tab (#2006): the open chapter written as a JATS article (or the
// whole book in BITS, as the tab bar's switch says), shown as highlighted
// XML or drawn as a page close to PubMed Central's, with what the writer
// and its checks found below, each linking to its line. The file follows
// the book a moment after an edit (`JatsBuilder`); it is written with the
// book's Export JATS… choices.

import { useEffect, useMemo, useState } from 'react';
import { Copy, RefreshCw } from '../../icons/index.js';
import { parseXml, type XmlElement } from 'postext/jats';
import { useSandboxLabels } from '../../context/SandboxContext.js';
import { IconButton, SegmentedControl, announce } from '../../ui/index.js';
import { useViewerControls } from '../viewerControls.js';
import { rebuildJats } from './JatsBuilder.js';
import { JATS_RENDERED_CSS } from './renderedCss.js';
import { JatsProblems } from './JatsProblems.js';
import { JatsRendered } from './JatsRendered.js';
import { JatsXmlView } from './JatsXmlView.js';
import { setJatsPrefs, useJatsPrefs, type JatsView } from './jatsPrefs.js';
import { useJatsSlot } from './jatsStore.js';
import type { JatsBuilt } from './jatsBuild.js';

/** Object URLs of the file's figures, by the path the XML names. */
function useAssetUrls(result: JatsBuilt | null): (path: string) => string | undefined {
  const urls = useMemo(() => new Map((result?.assets ?? []).map((a) => [a.path, URL.createObjectURL(new Blob([a.bytes as BlobPart], { type: a.mediaType }))])), [result]);
  useEffect(() => () => { for (const u of urls.values()) URL.revokeObjectURL(u); }, [urls]);
  return (path) => urls.get(path);
}

export function JatsViewport({ isDark = true }: { isDark?: boolean }) {
  const labels = useSandboxLabels();
  const { view, scope } = useJatsPrefs();
  const slot = useJatsSlot('pane');
  const result = slot.result;
  const assetUrl = useAssetUrls(result);
  const [copied, setCopied] = useState(false);
  const parsed = useMemo((): XmlElement | null => {
    if (!result || view !== 'rendered') return null;
    try {
      return parseXml(result.xml);
    } catch {
      return null;
    }
  }, [result, view]);

  useViewerControls('jats', {
    status: () => ({
      generating: slot.building,
      error: slot.error,
      jatsView: view,
      jatsScope: scope,
      ...(result ? { fileSize: new TextEncoder().encode(result.xml).byteLength } : {}),
      notices: (result?.warnings ?? []).map((w) => ({ kind: w.code, message: w.message, ...(w.path ? { path: w.path } : {}) })),
    }),
    set: (settings) => {
      setJatsPrefs({ ...(settings.jatsView ? { view: settings.jatsView } : {}), ...(settings.jatsScope ? { scope: settings.jatsScope } : {}) });
    },
    regenerate: () => rebuildJats(),
    file: () => (result ? { bytes: new TextEncoder().encode(result.xml), name: result.kind === 'bits' ? 'book-bits.xml' : 'article.xml', mime: 'application/xml' } : null),
  });

  const copy = async () => {
    if (!result) return;
    try {
      await navigator.clipboard.writeText(result.xml);
      setCopied(true);
      announce(labels.jatsCopied);
      setTimeout(() => setCopied(false), 1500);
    } catch { /* the browser refused: nothing to say */ }
  };

  const status = slot.error ? labels.jatsError.replace('__error__', () => slot.error!) : slot.building ? labels.jatsWriting : '';
  return (
    <div className="flex h-full w-full min-w-0 flex-col" style={{ backgroundColor: 'var(--surface)' }} data-testid="jats-viewport">
      <style>{JATS_RENDERED_CSS}</style>
      <div className="flex min-h-10 shrink-0 flex-wrap items-center gap-2 border-b border-(--rule) px-3 py-1" style={{ backgroundColor: 'var(--background)' }}>
        <SegmentedControl<JatsView>
          value={view}
          onValueChange={(next) => setJatsPrefs({ view: next })}
          ariaLabel={labels.jatsView}
          size="sm"
          options={[
            { value: 'xml', label: labels.jatsViewXml },
            { value: 'rendered', label: labels.jatsViewRendered },
          ]}
        />
        <span role="status" aria-live="polite" className="min-w-0 flex-1 truncate text-xs" style={{ color: slot.error ? 'var(--destructive)' : 'var(--slate)' }}>
          {status}
        </span>
        <IconButton label={labels.pdfCheckRegenerate} icon={<RefreshCw size={14} aria-hidden="true" />} onClick={() => rebuildJats()} disabled={slot.building} />
        <IconButton label={copied ? labels.jatsCopied : labels.jatsCopy} icon={<Copy size={14} aria-hidden="true" />} onClick={() => void copy()} disabled={!result} />
      </div>
      <div className="relative min-h-0 flex-1">
        {result && view === 'xml' && <JatsXmlView text={result.xml} isDark={isDark} label={labels.jatsXmlLabel} />}
        {result && view === 'rendered' && (
          <div className="h-full overflow-y-auto" tabIndex={0} role="region" aria-label={labels.jatsViewRendered}>
            {parsed ? <JatsRendered root={parsed} labels={labels} assetUrl={assetUrl} /> : null}
            <p className="jats-rendered-note">{labels.jatsRenderedNote}</p>
          </div>
        )}
      </div>
      {result && <JatsProblems warnings={result.warnings} targets={result.targets} />}
    </div>
  );
}
