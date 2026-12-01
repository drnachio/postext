'use client';

// What turning review mode on does around the Sandbox: a design panel left
// open gives way to the Manuscript panel (where the review is), and the
// pages are worked in Content mode, so a click on them selects text.

import { useEffect } from 'react';
import { useSandboxDispatch, useSandboxSelector } from '../context/SandboxContext.js';
import { editModeNow, setEditMode } from '../editing/editMode.js';
import { REVIEW_HIDDEN_PANELS, useReviewMode } from './reviewStore.js';

export function useReviewEffects(): void {
  const { on } = useReviewMode();
  const dispatch = useSandboxDispatch();
  const activePanel = useSandboxSelector((s) => s.activePanel);
  useEffect(() => {
    if (!on) return;
    if (activePanel !== null && REVIEW_HIDDEN_PANELS.has(activePanel)) dispatch({ type: 'SET_PANEL', payload: 'markdown' });
  }, [on, activePanel, dispatch]);
  useEffect(() => {
    if (on && editModeNow() === 'design') setEditMode('content');
  }, [on]);
}
