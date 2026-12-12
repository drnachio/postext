'use client';

// The JATS tab's XML (#2006): a read-only CodeMirror view with the XML
// language and the editor's theme, so the reader can scroll, select and
// copy it with the keyboard. A new file replaces the text and keeps the
// scroll position.

import { useEffect, useRef } from 'react';
import { EditorView, keymap, lineNumbers } from '@codemirror/view';
import { Compartment, EditorState } from '@codemirror/state';
import { defaultKeymap } from '@codemirror/commands';
import { HighlightStyle, foldGutter, syntaxHighlighting } from '@codemirror/language';
import { xml } from '@codemirror/lang-xml';
import { tags } from '@lezer/highlight';
import { getEditorTheme } from '../../editor/postextTheme.js';

/** The XML's own tokens, in the editor's colours. */
const xmlHighlight = HighlightStyle.define([
  { tag: tags.tagName, color: 'var(--brand)' },
  { tag: tags.attributeName, color: 'var(--slate)' },
  { tag: tags.attributeValue, color: 'var(--accent-blue)' },
  { tag: [tags.angleBracket, tags.definitionOperator], color: 'var(--slate)' },
  { tag: tags.comment, color: 'var(--slate)', fontStyle: 'italic' },
]);

export function JatsXmlView({ text, isDark, label }: { text: string; isDark: boolean; label: string }) {
  const hostRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const theme = useRef(new Compartment());
  const aria = useRef(new Compartment());

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;
    const view = new EditorView({
      state: EditorState.create({
        doc: text,
        extensions: [
          lineNumbers(),
          foldGutter(),
          xml(),
          EditorState.readOnly.of(true),
          keymap.of(defaultKeymap),
          theme.current.of([getEditorTheme(isDark), syntaxHighlighting(xmlHighlight)]),
          EditorView.lineWrapping,
          aria.current.of(EditorView.contentAttributes.of({ 'aria-label': label, 'aria-readonly': 'true', 'aria-multiline': 'true' })),
        ],
      }),
      parent: host,
    });
    viewRef.current = view;
    return () => {
      view.destroy();
      viewRef.current = null;
    };
    // Mount only: the text, theme and label follow below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    const current = view.state.doc.toString();
    if (current === text) return;
    const top = view.scrollDOM.scrollTop;
    view.dispatch({ changes: { from: 0, to: current.length, insert: text } });
    view.scrollDOM.scrollTop = top;
  }, [text]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: theme.current.reconfigure([getEditorTheme(isDark), syntaxHighlighting(xmlHighlight)]) });
  }, [isDark]);

  useEffect(() => {
    viewRef.current?.dispatch({ effects: aria.current.reconfigure(EditorView.contentAttributes.of({ 'aria-label': label, 'aria-readonly': 'true', 'aria-multiline': 'true' })) });
  }, [label]);

  return <div ref={hostRef} className="h-full min-h-0 overflow-hidden" data-testid="jats-xml" />;
}
