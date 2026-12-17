'use client';

import { memo, type FocusEventHandler } from 'react';
import { ArrowRight, BadgeCheck, Download, Printer, RefreshCw, ShieldCheck } from '../../icons/index.js';
import { useSandboxLabels } from '../../context/SandboxContext.js';
import { useCompactLayout } from '../../hooks/useCompactLayout.js';
import {
  FindToolbarButton,
  PinToolbarButton,
  ToolbarButton,
  ToolbarSeparator,
  useToolbarRootProps,
} from '../canvas/CanvasToolbar.js';

interface PdfToolbarProps {
  onRegenerate: () => void;
  onDownload: () => void;
  /** Read the PDF back and set it against what a printer asks for. */
  onCheck: () => void;
  onPrint: () => void;
  /** Show or hide the conformance report (#1996); left out when the PDF
   *  declares no conformance target. */
  onReport?: () => void;
  reportOpen?: boolean;
  onTogglePin: () => void;
  canDownload: boolean;
  canPrint: boolean;
  generating: boolean;
  pinned: boolean;
  hidden: boolean;
  dirty: boolean;
  onMouseEnter?: () => void;
  onMouseLeave?: () => void;
  onFocus?: FocusEventHandler<HTMLDivElement>;
  onBlur?: FocusEventHandler<HTMLDivElement>;
}

export const PdfToolbar = memo(function PdfToolbar({
  onRegenerate,
  onDownload,
  onCheck,
  onPrint,
  onReport,
  reportOpen,
  onTogglePin,
  canDownload,
  canPrint,
  generating,
  pinned,
  hidden,
  dirty,
  onMouseEnter,
  onMouseLeave,
  onFocus,
  onBlur,
}: PdfToolbarProps) {
  const labels = useSandboxLabels();
  const rootProps = useToolbarRootProps(hidden);
  // The arrow points at the toolbar from its left, which the docked phone
  // toolbar does not have room for.
  const compact = useCompactLayout();
  const showDirtyArrow = dirty && !generating && !hidden && !compact;
  return (
    <div
      role="toolbar"
      aria-label={labels.pdfToolbar}
      {...rootProps}
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
      onFocus={onFocus}
      onBlur={onBlur}
    >
      {showDirtyArrow && (
        <span
          role="img"
          aria-label={labels.pdfDirty}
          title={labels.pdfDirty}
          // Beside the toolbar, pointing at it: mirrored with the toolbar
          // in a right-to-left interface (the bounce with it).
          className="rtl:-scale-x-100"
          style={{
            position: 'absolute',
            insetInlineEnd: 'calc(100% + 6px)',
            top: 6,
            color: 'var(--brand)',
            display: 'inline-flex',
            pointerEvents: 'none',
          }}
        >
          <span style={{ display: 'inline-flex', animation: 'postext-dirty-bounce 1s ease-in-out infinite' }}>
            <ArrowRight size={18} aria-hidden="true" />
          </span>
        </span>
      )}
      <ToolbarButton
        icon={<RefreshCw size={16} aria-hidden="true" />}
        label={labels.pdfRegenerate}
        onClick={onRegenerate}
        disabled={generating}
        spinning={generating}
        accent={generating}
      />
      <ToolbarSeparator />
      <PinToolbarButton
        pinned={pinned}
        onToggle={onTogglePin}
        pinLabel={labels.toolbarPin}
        unpinLabel={labels.toolbarUnpin}
      />
      <ToolbarSeparator />
      <FindToolbarButton />
      <ToolbarSeparator />
      <ToolbarButton
        icon={<ShieldCheck size={16} aria-hidden="true" />}
        label={labels.pdfCheck}
        onClick={onCheck}
        disabled={!canDownload}
      />
      {onReport && (
        <ToolbarButton
          icon={<BadgeCheck size={16} aria-hidden="true" />}
          label={labels.pdfReport}
          onClick={onReport}
          disabled={generating}
          active={!!reportOpen}
        />
      )}
      <ToolbarButton
        icon={<Download size={16} aria-hidden="true" />}
        label={labels.pdfDownload}
        onClick={onDownload}
        disabled={!canDownload}
      />
      <ToolbarButton
        icon={<Printer size={16} aria-hidden="true" />}
        label={labels.pdfPrint}
        onClick={onPrint}
        disabled={!canPrint}
      />
    </div>
  );
});
