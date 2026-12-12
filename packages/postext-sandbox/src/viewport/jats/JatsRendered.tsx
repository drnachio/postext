'use client';

// The JATS tab's rendered view (#2006): the XML drawn as plain HTML, close
// to how PubMed Central shows an article — the journal line, the title,
// the authors with their affiliations, the abstract and keywords, then the
// sections with their figures, tables and formulas, the notes and the
// references. A BITS book is drawn the same way, its parts as sections.
// Only what the XML says is shown, in the Sandbox's colours and type.

import { createElement, Fragment, type MouseEvent, type ReactNode } from 'react';
import type { XmlElement, XmlNode } from 'postext/jats';
import type { SandboxLabels } from '../../types/labels.js';
import { allOf, articleMeta, child, kids, textOf } from './articleMeta.js';

export interface JatsRenderedProps {
  root: XmlElement;
  labels: SandboxLabels;
  /** The address of a figure's file, by the path its `xlink:href` names. */
  assetUrl?: (path: string) => string | undefined;
}

interface Ctx {
  labels: SandboxLabels;
  assetUrl: (path: string) => string | undefined;
  /** Section depth: h2 for a top section. */
  depth: number;
}

const INLINE: Record<string, string> = {
  italic: 'i', bold: 'b', sup: 'sup', sub: 'sub', monospace: 'code', underline: 'u', 'strike': 's',
};
const MATH_PREFIX = /^mml:/;
const domId = (id: string): string => `jats-${id}`;

/** A cross-reference: a link that scrolls to its target without touching
 *  the address (the fragment is the Sandbox's permalink). */
function jump(rid: string) {
  return (e: MouseEvent<HTMLAnchorElement>) => {
    e.preventDefault();
    const target = e.currentTarget.ownerDocument.getElementById(domId(rid));
    target?.scrollIntoView({ block: 'center' });
    if (target instanceof HTMLElement) target.focus({ preventScroll: true });
  };
}

/** MathML as the browser draws it: the `mml:` prefix dropped. */
function mathml(e: XmlElement, key: number | string): ReactNode {
  const props: Record<string, string> = { key: String(key) };
  for (const [k, v] of Object.entries(e.attrs)) if (!k.startsWith('xmlns') && !k.includes(':')) props[k] = v;
  return createElement(e.name.replace(MATH_PREFIX, ''), props, ...e.children.map((c, i) => (typeof c === 'string' ? c : mathml(c, i))));
}

/** A formula: its MathML when it has one, else its TeX. */
function formula(e: XmlElement, key: number | string): ReactNode {
  const mml = allOf(e, 'mml:math')[0];
  if (mml) return mathml(mml, key);
  const tex = allOf(e, 'tex-math')[0];
  return <code key={key} dir="ltr">{textOf(tex ?? e)}</code>;
}

function inlines(nodes: readonly XmlNode[], ctx: Ctx): ReactNode[] {
  return nodes.map((n, i) => (typeof n === 'string' ? n : inline(n, ctx, i)));
}

function inline(e: XmlElement, ctx: Ctx, key: number | string): ReactNode {
  const tag = INLINE[e.name];
  if (tag) return createElement(tag, { key }, ...inlines(e.children, ctx));
  switch (e.name) {
    case 'sc': return <span key={key} style={{ fontVariant: 'small-caps' }}>{inlines(e.children, ctx)}</span>;
    case 'xref': {
      const rid = (e.attrs.rid ?? '').split(/\s+/)[0];
      return rid ? <a key={key} href={`#${domId(rid)}`} onClick={jump(rid)}>{inlines(e.children, ctx)}</a> : <Fragment key={key}>{inlines(e.children, ctx)}</Fragment>;
    }
    case 'ext-link':
    case 'uri': {
      const href = e.attrs['xlink:href'] ?? textOf(e);
      return /^(https?:|mailto:)/i.test(href) ? <a key={key} href={href} rel="noreferrer">{inlines(e.children, ctx)}</a> : <Fragment key={key}>{inlines(e.children, ctx)}</Fragment>;
    }
    case 'email': return <a key={key} href={`mailto:${textOf(e)}`}>{textOf(e)}</a>;
    case 'inline-formula': return formula(e, key);
    case 'mml:math': return mathml(e, key);
    case 'inline-graphic': {
      const src = ctx.assetUrl(e.attrs['xlink:href'] ?? '');
      return src ? <img key={key} src={src} alt={textOf(child(e, 'alt-text'))} style={{ display: 'inline', height: '1em' }} /> : null;
    }
    case 'fn': case 'alt-text': case 'target': return null;
    default: return <Fragment key={key}>{inlines(e.children, ctx)}</Fragment>;
  }
}

/** A caption's label and text: "Figure 1. The sensors". */
function caption(e: XmlElement, ctx: Ctx): ReactNode {
  const label = child(e, 'label');
  const cap = child(e, 'caption');
  if (!label && !cap) return null;
  return (
    <>
      {label && <b>{inlines(label.children, ctx)}{cap ? '. ' : ''}</b>}
      {cap && kids(cap).map((c, i) => (c.name === 'title' ? <b key={i}>{inlines(c.children, ctx)} </b> : <Fragment key={i}>{inlines(c.children, ctx)} </Fragment>))}
    </>
  );
}

function heading(depth: number, content: ReactNode, key?: number | string): ReactNode {
  const level = Math.min(6, Math.max(2, depth));
  return createElement(`h${level}`, { key, className: level === 2 ? 'jats-h2' : 'jats-h3' }, content);
}

function blocks(nodes: readonly XmlNode[], ctx: Ctx): ReactNode[] {
  return nodes.map((n, i) => (typeof n === 'string' ? (n.trim() ? <p key={i}>{n}</p> : null) : block(n, ctx, i)));
}

function block(e: XmlElement, ctx: Ctx, key: number | string): ReactNode {
  const id = e.attrs.id ? domId(e.attrs.id) : undefined;
  switch (e.name) {
    case 'p': return <p key={key} id={id}>{inlines(e.children, ctx)}</p>;
    case 'title': case 'label': case 'alt-text': case 'book-part-meta': case 'front-matter-part': return null;
    case 'sec': case 'ack': case 'app': case 'book-part': case 'boxed-text': {
      const title = child(e, 'title') ?? child(child(child(e, 'book-part-meta'), 'title-group'), 'title');
      const label = child(e, 'label') ?? child(child(child(e, 'book-part-meta'), 'title-group'), 'label');
      const inner = { ...ctx, depth: ctx.depth + 1 };
      const body = (
        <>
          {title && heading(ctx.depth, <>{label && <>{inlines(label.children, ctx)} </>}{inlines(title.children, ctx)}</>)}
          {blocks(e.children, inner)}
        </>
      );
      return e.name === 'boxed-text'
        ? <aside key={key} id={id} tabIndex={id ? -1 : undefined} className="jats-box">{body}</aside>
        : <section key={key} id={id} tabIndex={id ? -1 : undefined}>{body}</section>;
    }
    case 'list': {
      const Tag = e.attrs['list-type'] === 'order' ? 'ol' : 'ul';
      return <Tag key={key} id={id}>{kids(e).filter((c) => c.name === 'list-item').map((li, i) => <li key={i}>{blocks(li.children, ctx)}</li>)}</Tag>;
    }
    case 'def-list':
      return <dl key={key} id={id}>{kids(e).filter((c) => c.name === 'def-item').map((d, i) => <Fragment key={i}><dt>{inlines(child(d, 'term')?.children ?? [], ctx)}</dt><dd>{blocks(child(d, 'def')?.children ?? [], ctx)}</dd></Fragment>)}</dl>;
    case 'disp-quote': return <blockquote key={key} id={id}>{blocks(e.children, ctx)}</blockquote>;
    case 'preformat': case 'code': return <pre key={key} id={id} dir="ltr"><code>{textOf(e)}</code></pre>;
    case 'disp-formula': return <div key={key} id={id} tabIndex={id ? -1 : undefined} className="jats-formula">{formula(e, 0)}{child(e, 'label') && <span className="jats-formula-label">{textOf(child(e, 'label'))}</span>}</div>;
    case 'fig': {
      const graphic = allOf(e, 'graphic')[0];
      const src = graphic ? ctx.assetUrl(graphic.attrs['xlink:href'] ?? '') : undefined;
      const alt = textOf(child(e, 'alt-text') ?? (graphic && child(graphic, 'alt-text')));
      return (
        <figure key={key} id={id} tabIndex={id ? -1 : undefined} className="jats-fig">
          {src ? <img src={src} alt={alt} /> : <div className="jats-fig-missing">{graphic?.attrs['xlink:href'] ?? ''}</div>}
          <figcaption>{caption(e, ctx)}</figcaption>
        </figure>
      );
    }
    case 'table-wrap': {
      const table = allOf(e, 'table')[0];
      return (
        <figure key={key} id={id} tabIndex={id ? -1 : undefined} className="jats-table">
          <figcaption>{caption(e, ctx)}</figcaption>
          {table && <div className="jats-table-scroll">{htmlTable(table, ctx)}</div>}
          {kids(e).filter((c) => c.name === 'table-wrap-foot').map((f, i) => <div key={i} className="jats-table-foot">{blocks(f.children, ctx)}</div>)}
        </figure>
      );
    }
    case 'fn-group': {
      return (
        <section key={key}>
          {heading(2, ctx.labels.jatsNotes)}
          <ol>{kids(e).filter((c) => c.name === 'fn').map((fn, i) => <li key={i} id={fn.attrs.id ? domId(fn.attrs.id) : undefined} tabIndex={-1}>{blocks(fn.children, ctx)}</li>)}</ol>
        </section>
      );
    }
    case 'ref-list': {
      const title = child(e, 'title');
      return (
        <section key={key}>
          {heading(2, title ? inlines(title.children, ctx) : ctx.labels.jatsReferences)}
          <ol className="jats-refs">
            {kids(e).filter((c) => c.name === 'ref').map((ref, i) => {
              const cite = child(ref, 'mixed-citation') ?? child(ref, 'element-citation') ?? ref;
              return <li key={i} id={ref.attrs.id ? domId(ref.attrs.id) : undefined} tabIndex={-1}>{cite.name === 'element-citation' ? textOf(cite).replace(/\s+/g, ' ').trim() : inlines(cite.children, ctx)}</li>;
            })}
          </ol>
        </section>
      );
    }
    case 'graphic': {
      const src = ctx.assetUrl(e.attrs['xlink:href'] ?? '');
      return src ? <img key={key} src={src} alt={textOf(child(e, 'alt-text'))} /> : null;
    }
    case 'table': return <div key={key} className="jats-table-scroll">{htmlTable(e, ctx)}</div>;
    case 'body': case 'back': case 'book-body': case 'book-back': case 'front-matter': case 'named-book-part-body': case 'glossary': case 'index': case 'toc':
      return <Fragment key={key}>{blocks(e.children, ctx)}</Fragment>;
    default:
      return <Fragment key={key}>{blocks(e.children, ctx)}</Fragment>;
  }
}

/** A table as XHTML: JATS tables are written in its elements. */
function htmlTable(t: XmlElement, ctx: Ctx): ReactNode {
  const cell = (c: XmlElement, i: number) => {
    const Tag = c.name === 'th' ? 'th' : 'td';
    const span = { ...(c.attrs.colspan ? { colSpan: Number(c.attrs.colspan) } : {}), ...(c.attrs.rowspan ? { rowSpan: Number(c.attrs.rowspan) } : {}) };
    return <Tag key={i} {...span}>{inlines(c.children, ctx)}</Tag>;
  };
  const row = (r: XmlElement, i: number) => <tr key={i}>{kids(r).filter((c) => c.name === 'td' || c.name === 'th').map(cell)}</tr>;
  const group = (g: XmlElement, i: number) => createElement(g.name === 'thead' || g.name === 'tfoot' ? g.name : 'tbody', { key: i }, kids(g).filter((r) => r.name === 'tr').map(row));
  const parts = kids(t);
  const loose = parts.filter((p) => p.name === 'tr');
  return (
    <table>
      {parts.filter((p) => p.name === 'thead' || p.name === 'tbody' || p.name === 'tfoot').map(group)}
      {loose.length > 0 && <tbody>{loose.map(row)}</tbody>}
    </table>
  );
}

export function JatsRendered({ root, labels, assetUrl = () => undefined }: JatsRenderedProps) {
  const meta = articleMeta(root);
  const ctx: Ctx = { labels, assetUrl, depth: 2 };
  const body = root.name === 'book' ? [child(root, 'front-matter'), child(root, 'book-body'), child(root, 'book-back')] : [child(root, 'body'), child(root, 'back')];
  return (
    <article className="jats-rendered" lang={root.attrs['xml:lang']} data-testid="jats-rendered">
      <header>
        {(meta.journal || meta.citation) && (
          <p className="jats-journal">{[meta.journal, meta.citation].filter(Boolean).join('. ')}</p>
        )}
        {meta.title && <h1>{inlines(meta.title.children, ctx)}</h1>}
        {meta.subtitle && <p className="jats-subtitle">{inlines(meta.subtitle.children, ctx)}</p>}
        {meta.authors.length > 0 && (
          <p className="jats-authors">
            {meta.authors.map((a, i) => (
              <Fragment key={i}>
                {i > 0 && ', '}
                <span>{a.name}</span>
                {(a.affs.length > 0 || a.corresponding) && <sup>{[a.affs.join(','), a.corresponding ? '*' : ''].filter(Boolean).join(' ')}</sup>}
              </Fragment>
            ))}
          </p>
        )}
        {meta.affiliations.length > 0 && (
          <ol className="jats-affs">
            {meta.affiliations.map((a) => <li key={a.id}>{a.text}</li>)}
          </ol>
        )}
        {meta.doi && <p className="jats-doi" dir="ltr">doi: {meta.doi}</p>}
      </header>
      {meta.abstracts.map((abs, i) => {
        const title = child(abs, 'title');
        return (
          <section key={i} className="jats-abstract">
            {heading(2, title ? inlines(title.children, ctx) : labels.jatsAbstract)}
            {blocks(abs.children, { ...ctx, depth: 3 })}
          </section>
        );
      })}
      {meta.keywords.length > 0 && <p className="jats-kwd">{meta.keywords.join('; ')}</p>}
      {body.map((b, i) => (b ? <Fragment key={i}>{blocks(b.children, ctx)}</Fragment> : null))}
    </article>
  );
}
