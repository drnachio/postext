'use client';

// Keep the panel's PDF download separate from its canvas proofs.
import { useCallback, useEffect, useRef, useState } from 'react';
import { createPdfWorker, type PdfWorkerHandle, type RenderProgress } from 'postext-pdf/worker';
import { useSandboxLabels } from '../../context/SandboxContext.js';
import { downloadBytes } from '../../storage/persistence/files.js';
import { announce } from '../../ui/announcer.js';
import { createPdfFontProvider } from '../../viewport/pdf/pdfFontProvider.js';
import type { Warning } from '../../warnings/types.js';
import { useLayoutWorker } from '../../worker/useLayoutWorker.js';
import type { CoverState } from '../useCover.js';
import { canvasJpeg, paintCoverZone } from '../paintCover.js';
import { coverFileName as fileName, writeCoverPdf } from '../coverPdf.js';
import { canvasPng, paintCoverProof } from '../coverProof.js';
import { getGuides } from '../coverGuides.js';

export interface CoverExport {
  busy: boolean;
  progress: RenderProgress | null;
  error: string | null;
  /** The preflight's findings on the last sheet written. */
  findings: readonly Warning[] | null;
  exportPdf: () => Promise<void>;
  exportFront: () => Promise<void>;
  /** The whole sheet at 300 DPI with the guides that are on. */
  exportProof: () => Promise<void>;
}

export function useCoverExport(state: CoverState): CoverExport {
  const labels = useSandboxLabels();
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<RenderProgress | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [findings, setFindings] = useState<readonly Warning[] | null>(null);
  const workerRef = useRef<PdfWorkerHandle | null>(null);
  const { printPdf } = useLayoutWorker('pdf');
  const providerRef = useRef<ReturnType<typeof createPdfFontProvider> | null>(null);
  const pending = useRef<AbortController | null>(null);
  useEffect(() => () => {
    pending.current?.abort();
    workerRef.current?.dispose();
    workerRef.current = null;
  }, []);

  const { built, doc } = state;
  const base = built ? fileName(`${built.sheets.version}-${built.sheet.kind}`) : 'cover';

  const exportPdf = useCallback(async () => {
    if (!built || !doc || busy) return;
    setBusy(true);
    setError(null);
    setProgress(null);
    const controller = new AbortController();
    pending.current = controller;
    try {
      const writer = printPdf ? { print: printPdf, signal: controller.signal } : {
        doc, worker: workerRef.current ??= createPdfWorker(),
        fontProvider: providerRef.current ??= createPdfFontProvider(),
      };
      const { bytes, findings: found } = await writeCoverPdf(built, writer, setProgress);
      if (controller.signal.aborted) return;
      setFindings(found);
      downloadBytes(bytes, `${base}.pdf`, 'application/pdf');
      announce(labels.coverExported);
    } catch (err) {
      if (controller.signal.aborted) return;
      const message = err instanceof Error ? err.message : String(err);
      setError(message);
      announce(labels.coverExportFailed.replace('__error__', message));
    } finally {
      if (pending.current === controller) pending.current = null;
      if (!controller.signal.aborted) {
        setBusy(false);
        setProgress(null);
      }
    }
  }, [built, doc, busy, base, printPdf, labels.coverExported, labels.coverExportFailed]);

  const exportFront = useCallback(async () => {
    if (!built || !doc) return;
    const canvas = paintCoverZone(built, doc, 'front', 2400);
    const jpeg = canvas ? await canvasJpeg(canvas) : null;
    if (canvas) { canvas.width = 0; canvas.height = 0; }
    if (!jpeg) {
      setError(labels.coverPreviewFailed);
      return;
    }
    downloadBytes(jpeg, `${fileName(`${built.sheets.version}-front`)}.jpg`, 'image/jpeg');
  }, [built, doc, labels.coverPreviewFailed]);

  const exportProof = useCallback(async () => {
    if (!built || !doc) return;
    const canvas = paintCoverProof(built, doc, getGuides().families);
    const png = canvas ? await canvasPng(canvas) : null;
    if (canvas) { canvas.width = 0; canvas.height = 0; }
    if (!png) {
      setError(labels.coverPreviewFailed);
      return;
    }
    downloadBytes(png, `${base}-proof.png`, 'image/png');
  }, [built, doc, base, labels.coverPreviewFailed]);

  return { busy, progress, error, findings, exportPdf, exportFront, exportProof };
}
