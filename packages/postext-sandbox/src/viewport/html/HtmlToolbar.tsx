'use client';

import type { FocusEventHandler } from 'react';
import {
  AArrowUp,
  AArrowDown,
  AlignLeft,
  Columns3,
  RefreshCw,
  ChevronLeft,
  ChevronRight,
} from '../../icons/index.js';
import { useSandbox } from '../../context/SandboxContext.js';
import {
  PinToolbarButton,
  ToolbarButton,
  ToolbarSeparator,
  useToolbarRootProps,
  PageTurnButtons,
} from '../canvas/CanvasToolbar.js';

type ColumnMode = 'single' | 'multi';

interface HtmlToolbarProps {
  fontScale: number;
  columnMode: ColumnMode;
  /** The book can't be read as a vertical scroll (vertical writing). */
  singleColumnUnavailable?: boolean;
  generating: boolean;
  pinned: boolean;
  hidden: boolean;
  canScrollPrev: boolean;
  canScrollNext: boolean;
  /** The pages run right to left (a right-bound book): the left arrow
   *  goes to the next page. */
  rightToLeft?: boolean;
  onRegenerate: () => void;
  onTogglePin: () => void;
  onFontScaleUp: () => void;
  onFontScaleDown: () => void;
  onSetColumnMode: (mode: ColumnMode) => void;
  onScrollColumn: (delta: number) => void;
  onMouseEnter?: () => void;
  onMouseLeave?: () => void;
  onFocus?: FocusEventHandler<HTMLDivElement>;
  onBlur?: FocusEventHandler<HTMLDivElement>;
}

export function HtmlToolbar({
  fontScale,
  columnMode,
  singleColumnUnavailable = false,
  generating,
  pinned,
  hidden,
  canScrollPrev,
  canScrollNext,
  rightToLeft = false,
  onRegenerate,
  onTogglePin,
  onFontScaleUp,
  onFontScaleDown,
  onSetColumnMode,
  onScrollColumn,
  onMouseEnter,
  onMouseLeave,
  onFocus,
  onBlur,
}: HtmlToolbarProps) {
  const { state } = useSandbox();
  const { labels } = state;
  const rootProps = useToolbarRootProps(hidden, true);
  const prevDisabled = columnMode !== 'multi' || !canScrollPrev;
  const nextDisabled = columnMode !== 'multi' || !canScrollNext;

  return (
    <div
      role="toolbar"
      aria-label={labels.htmlToolbar}
      {...rootProps}
      onMouseEnter={onMouseEnter}
      onMouseLeave={onMouseLeave}
      onFocus={onFocus}
      onBlur={onBlur}
    >
      <ToolbarButton
        icon={<RefreshCw size={16} aria-hidden="true" />}
        label={labels.htmlRegenerate}
        onClick={onRegenerate}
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
      <ToolbarButton
        icon={<AArrowUp size={16} aria-hidden="true" />}
        label={labels.fontScaleUp}
        onClick={onFontScaleUp}
        disabled={fontScale >= 2.5 - 1e-6}
      />
      <ToolbarButton
        icon={<AArrowDown size={16} aria-hidden="true" />}
        label={labels.fontScaleDown}
        onClick={onFontScaleDown}
        disabled={fontScale <= 0.6 + 1e-6}
      />
      <ToolbarSeparator />
      <ToolbarButton
        icon={<AlignLeft size={16} aria-hidden="true" />}
        label={singleColumnUnavailable ? labels.singleColumnUnavailable : labels.singleColumn}
        onClick={() => onSetColumnMode('single')}
        active={columnMode === 'single'}
        disabled={singleColumnUnavailable}
      />
      <ToolbarButton
        icon={<Columns3 size={16} aria-hidden="true" />}
        label={labels.multiColumn}
        onClick={() => onSetColumnMode('multi')}
        active={columnMode === 'multi'}
      />
      <ToolbarSeparator />
      <PageTurnButtons>
      <ToolbarButton
        icon={<ChevronLeft size={16} aria-hidden="true" />}
        label={rightToLeft ? labels.nextColumn : labels.previousColumn}
        onClick={() => onScrollColumn(rightToLeft ? 1 : -1)}
        disabled={rightToLeft ? nextDisabled : prevDisabled}
      />
      <ToolbarButton
        icon={<ChevronRight size={16} aria-hidden="true" />}
        label={rightToLeft ? labels.previousColumn : labels.nextColumn}
        onClick={() => onScrollColumn(rightToLeft ? -1 : 1)}
        disabled={rightToLeft ? prevDisabled : nextDisabled}
      />
      </PageTurnButtons>
    </div>
  );
}
