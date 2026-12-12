// The `<meta name="citation_*">` tags (Highwire Press) of a journal
// article's HTML page (#1964): what Google Scholar, Zotero and other
// indexers read, from the `article` key of the front matter.

import { readArticle } from '../article/parse.js';
import { affiliationLine, authorText } from '../article/text.js';

const escapeAttr = (s: string) => s.replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]!);

/** `2026-03-01` → `2026/03/01`, the form Highwire tags write a date in. */
const slashDate = (iso: string) => iso.replace(/-/g, '/');

/** The page's citation tags, one per line; none when the front matter has
 *  no `article` key. `pdfUrl` is the address of the article's PDF, when the
 *  host publishes one beside the page. */
export function citationMetaTags(metadata: Readonly<Record<string, unknown>> | undefined, options: { title?: string; pdfUrl?: string } = {}): string[] {
  const { article: a } = readArticle(metadata);
  if (!a) return [];
  const out: string[] = [];
  const tag = (name: string, value: string | undefined) => {
    if (value?.trim()) out.push(`<meta name="${name}" content="${escapeAttr(value.trim())}">`);
  };
  tag('description', a.abstract);
  tag('citation_title', a.title ?? options.title);
  for (const author of a.authors) {
    tag('citation_author', authorText(author));
    for (const id of author.affiliations) tag('citation_author_institution', affiliationLine(a, id));
    if (author.orcid) tag('citation_author_orcid', `https://orcid.org/${author.orcid}`);
    if (author.email) tag('citation_author_email', author.email);
  }
  tag('citation_journal_title', a.journal?.title);
  tag('citation_journal_abbrev', a.journal?.abbrev);
  tag('citation_publisher', a.journal?.publisher);
  tag('citation_issn', a.journal?.issn?.print);
  tag('citation_issn', a.journal?.issn?.electronic);
  tag('citation_volume', a.volume);
  tag('citation_issue', a.issue);
  tag('citation_firstpage', a.fpage ?? a.elocation);
  tag('citation_lastpage', a.lpage);
  tag('citation_doi', a.doi);
  const published = a.dates.published ?? a.dates.epub;
  if (published) tag('citation_publication_date', slashDate(published));
  if (a.dates.epub) tag('citation_online_date', slashDate(a.dates.epub));
  if (a.keywords.length) tag('citation_keywords', a.keywords.join('; '));
  tag('citation_language', a.lang);
  tag('citation_pdf_url', options.pdfUrl);
  return out;
}
