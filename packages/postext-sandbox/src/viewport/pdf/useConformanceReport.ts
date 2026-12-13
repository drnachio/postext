'use client';

// The PDF tab's side of the conformance report (#1996): a PDF written with
// conformance targets is read back on the PDF worker, and the report is
// shown beside it until closed.

import { useCallback, useMemo, useRef, useState } from 'react';
import type { PostextConfig } from 'postext';
import type { PdfArchiveReport, PdfWarning, PdfWorkerHandle } from 'postext-pdf/worker';
import { requestSettingsSection } from '../../context/settingsNavigation.js';
import { saveSectionState, saveSettingsGroup } from '../../storage/persistence.js';
import { buildConformanceReport, declaredTargets, type ConformanceReportData } from './conformanceData.js';

interface Recorded {
  bytes: Uint8Array;
  config: PostextConfig;
  warnings: readonly PdfWarning[];
  fileName: string;
  report?: PdfArchiveReport;
  reading: boolean;
}

export interface ConformanceReportState {
  data: ConformanceReportData | undefined;
  reading: boolean;
  unreadable: boolean;
  open: boolean;
  setOpen: (open: boolean) => void;
  /** A PDF was written: read it back when its config declares targets. */
  record: (bytes: Uint8Array, config: PostextConfig, warnings: readonly PdfWarning[], fileName: string) => void;
  clear: () => void;
}

/** `openByDefault`: shown after the first conformant export (not on a
 *  phone, where it would cover the PDF). */
export function useConformanceReport(worker: () => PdfWorkerHandle, openByDefault: boolean): ConformanceReportState {
  const [recorded, setRecorded] = useState<Recorded | null>(null);
  const [open, setOpen] = useState(openByDefault);
  const workerRef = useRef(worker);
  workerRef.current = worker;

  const record = useCallback((bytes: Uint8Array, config: PostextConfig, warnings: readonly PdfWarning[], fileName: string) => {
    if (declaredTargets(config).length === 0) {
      setRecorded(null);
      return;
    }
    setRecorded({ bytes, config, warnings, fileName, reading: true });
    const settle = (report: PdfArchiveReport | undefined) => {
      setRecorded((r) => (r?.bytes === bytes ? { ...r, reading: false, ...(report ? { report } : {}) } : r));
    };
    workerRef.current().readArchive(bytes).then(settle, () => settle(undefined));
  }, []);

  const clear = useCallback(() => setRecorded(null), []);

  const data = useMemo(
    () => (recorded ? buildConformanceReport({ config: recorded.config, warnings: recorded.warnings, report: recorded.report, fileName: recorded.fileName }) : undefined),
    [recorded],
  );

  return {
    data,
    reading: !!recorded?.reading,
    unreadable: !!recorded && !recorded.reading && !recorded.report,
    open,
    setOpen,
    record,
    clear,
  };
}

/** Open Design › Output › PDF generation at a setting (a JSON pointer).
 *  `openPanel` opens the Design panel when it is closed. */
export function openPdfSetting(pointer: string, openPanel: () => void): void {
  saveSectionState('page:pdfGeneration', true);
  if (!requestSettingsSection({ group: 'output', section: 'pdfGeneration', focus: { path: pointer } })) {
    saveSettingsGroup('output');
    openPanel();
  }
}
