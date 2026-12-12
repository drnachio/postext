// The JATS tab's rendered view (#2006), in the Sandbox's colours: a column
// of serif text as a repository's article page sets it, the headings and
// labels in the interface's type, the links underlined in the text colour
// (AAA contrast in both themes).

export const JATS_RENDERED_CSS = `
.jats-rendered { max-width: 46rem; margin: 0 auto; padding: 1.5rem 1.25rem 1rem; color: var(--foreground); font-family: var(--font-serif, Georgia, 'Times New Roman', serif); font-size: 15px; line-height: 1.6; }
.jats-rendered h1 { font-size: 1.55em; line-height: 1.25; margin: 0.2em 0 0.4em; font-weight: 700; }
.jats-rendered h2, .jats-rendered h3, .jats-rendered h4, .jats-rendered h5, .jats-rendered h6 { font-family: var(--font-sans, system-ui, sans-serif); line-height: 1.3; margin: 1.4em 0 0.5em; }
.jats-rendered .jats-h2 { font-size: 1.15em; border-bottom: 1px solid var(--rule); padding-bottom: 0.2em; }
.jats-rendered .jats-h3 { font-size: 1em; }
.jats-rendered p { margin: 0 0 0.8em; }
.jats-rendered a { color: var(--foreground); text-decoration: underline; text-underline-offset: 2px; }
.jats-rendered a:focus-visible, .jats-rendered [tabindex="-1"]:focus-visible { outline: 2px solid var(--brand); outline-offset: 2px; }
.jats-rendered .jats-journal, .jats-rendered .jats-doi, .jats-rendered .jats-kwd { font-family: var(--font-sans, system-ui, sans-serif); font-size: 0.82em; color: var(--slate); margin: 0 0 0.4em; }
.jats-rendered .jats-subtitle { font-size: 1.1em; margin-top: -0.2em; }
.jats-rendered .jats-authors { font-family: var(--font-sans, system-ui, sans-serif); font-size: 0.95em; margin: 0 0 0.3em; }
.jats-rendered .jats-affs { font-family: var(--font-sans, system-ui, sans-serif); font-size: 0.8em; color: var(--slate); margin: 0 0 0.6em; padding-inline-start: 1.2em; }
.jats-rendered .jats-abstract { background: var(--background); border: 1px solid var(--rule); border-radius: 6px; padding: 0.2em 1em 0.4em; margin: 1em 0; }
.jats-rendered .jats-abstract h2 { border: 0; margin-top: 0.6em; }
.jats-rendered figure { margin: 1.2em 0; }
.jats-rendered figure img { display: block; max-width: 100%; height: auto; margin: 0 auto 0.5em; background: #fff; }
.jats-rendered figcaption { font-family: var(--font-sans, system-ui, sans-serif); font-size: 0.85em; }
.jats-rendered .jats-fig-missing { border: 1px dashed var(--rule); padding: 1.5em; text-align: center; color: var(--slate); font-size: 0.8em; }
.jats-rendered .jats-table-scroll { overflow-x: auto; margin: 0.5em 0; }
.jats-rendered table { border-collapse: collapse; font-family: var(--font-sans, system-ui, sans-serif); font-size: 0.85em; }
.jats-rendered th, .jats-rendered td { border: 1px solid var(--rule); padding: 0.3em 0.6em; text-align: start; vertical-align: top; }
.jats-rendered th { background: var(--background); }
.jats-rendered .jats-table-foot { font-size: 0.8em; color: var(--slate); }
.jats-rendered .jats-formula { display: flex; align-items: center; justify-content: center; gap: 1em; margin: 0.8em 0; overflow-x: auto; }
.jats-rendered .jats-formula-label { color: var(--slate); }
.jats-rendered blockquote { margin: 1em 0; padding-inline-start: 1em; border-inline-start: 3px solid var(--rule); }
.jats-rendered .jats-box { border: 1px solid var(--rule); border-radius: 6px; padding: 0.2em 1em; margin: 1em 0; }
.jats-rendered pre { overflow-x: auto; background: var(--background); padding: 0.6em; font-size: 0.85em; }
.jats-rendered .jats-refs { font-size: 0.88em; padding-inline-start: 1.6em; }
.jats-rendered .jats-refs li { margin-bottom: 0.4em; }
.jats-rendered-note { max-width: 46rem; margin: 0 auto; padding: 0 1.25rem 1.5rem; font-size: 12px; color: var(--slate); }
`;
