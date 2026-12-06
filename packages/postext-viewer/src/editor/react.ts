/**
 * `<PageEditor>`: the page editor as a React component
 * (postext-viewer/editor/react; an entry of its own, so that a host of
 * `<PostextViewer>` alone loads no layout worker). The text is the
 * editor's while the person writes: `onChange` says what it became, and a
 * `markdown` prop that is another text than the editor's replaces it.
 */
import { createElement, forwardRef, useEffect, useImperativeHandle, useRef, useState, type CSSProperties } from 'react';
import { createPageEditor } from './editor.js';
import type { PageEditor as EditorHandle, PageEditorEvents, PageEditorOptions } from './types.js';

export interface PageEditorProps extends PageEditorOptions {
  className?: string;
  style?: CSSProperties;
  onChange?: (change: PageEditorEvents['change']) => void;
  onLayout?: (event: PageEditorEvents['layout']) => void;
  onError?: (event: PageEditorEvents['error']) => void;
  /** The editor is made: its first pages are laid out. */
  onReady?: (editor: EditorHandle) => void;
}

export const PageEditor = forwardRef<EditorHandle | null, PageEditorProps>(function PageEditor(props, ref) {
  const host = useRef<HTMLDivElement>(null);
  const latest = useRef(props);
  latest.current = props;
  const [editor, setEditor] = useState<EditorHandle | null>(null);
  useImperativeHandle(ref, () => editor as EditorHandle, [editor]);

  // Made once, with the options of that render; the first layout takes a
  // moment, and a component gone meanwhile leaves nothing behind.
  useEffect(() => {
    if (!host.current) return;
    let gone = false;
    let made: EditorHandle | null = null;
    createPageEditor(host.current, latest.current).then(
      (e) => {
        if (gone) {
          e.destroy();
          return;
        }
        made = e;
        e.on('change', (event) => latest.current.onChange?.(event));
        e.on('layout', (event) => latest.current.onLayout?.(event));
        e.on('error', (event) => latest.current.onError?.(event));
        setEditor(e);
        latest.current.onReady?.(e);
      },
      (error: unknown) => {
        if (!gone) latest.current.onError?.({ error });
      },
    );
    return () => {
      gone = true;
      made?.destroy();
      setEditor(null);
    };
  }, []);

  useEffect(() => {
    if (editor && props.markdown !== editor.markdown) editor.setMarkdown(props.markdown);
  }, [editor, props.markdown]);
  const design = useRef({ config: props.config, resources: props.resources });
  useEffect(() => {
    if (!editor || (design.current.config === props.config && design.current.resources === props.resources)) return;
    design.current = { config: props.config, resources: props.resources };
    editor.setConfig(props.config, props.resources);
  }, [editor, props.config, props.resources]);

  return createElement('div', { ref: host, className: props.className, style: { position: 'relative', ...props.style } });
});
