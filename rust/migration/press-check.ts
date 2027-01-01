// Read PDF/X files and check the rules of their standard that the bytes show.
//
//   press-check.ts FILE.pdf...          one JSON line for each file
//   press-check.ts --books FOLDER COMMAND...
//                                       write the public books as PDF/X-1a and
//                                       PDF/X-4 with COMMAND and check them
//
// OFFLINE=1 uses only bundled and cached fonts. Use a fresh results folder.
// ONLY and EVERY choose the books as in native-validators.py. The exit code is
// 1 if a rule is broken. This is no validator of ISO 15930: the rules that
// need the colours of every operator, the contents of a font program or of a
// profile, and the printing condition itself are left to a press preflight
// tool. veraPDF has no profile for PDF/X. Run it with the `bun` of
// packages/postext-cli.
import { spawnSync } from 'node:child_process';
import { existsSync, globSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { PDFArray, PDFBool, PDFDict, PDFDocument, PDFName, PDFNumber, PDFRawStream, decodePDFRawStream, type PDFObject } from '../../packages/postext-pdf/node_modules/pdf-lib';
import { inspectPrintPdf } from '../../packages/postext-pdf/src/print/inspectPdf';

const n = (key: string) => PDFName.of(key);

async function check(bytes: Uint8Array) {
  const report = await inspectPrintPdf(bytes);
  const pdf = await PDFDocument.load(bytes, { updateMetadata: false });
  const at = (o: PDFObject | undefined) => pdf.context.lookup(o);
  const get = (d: PDFDict, key: string) => at(d.get(n(key)));
  const old = report.pdfx !== 'PDF/X-4';
  const broken: string[] = [];
  const rule = (ok: unknown, name: string) => {
    if (!ok && !broken.includes(name)) broken.push(name);
  };
  const info = at(pdf.context.trailerInfo.Info);
  const tail = new TextDecoder('latin1').decode(bytes);
  rule(report.version === (old ? '1.4' : '1.6'), 'version of the header');
  rule(info instanceof PDFDict && ['Title', 'CreationDate', 'ModDate', 'GTS_PDFXVersion'].every((k) => get(info, k)), 'title, dates and version in Info');
  rule(info instanceof PDFDict && ['True', 'False'].includes(String(get(info, 'Trapped')).slice(1)), 'Trapped');
  rule(pdf.context.trailerInfo.ID, 'file identifier');
  rule(!pdf.context.trailerInfo.Encrypt, 'no encryption');
  const meta = get(pdf.catalog, 'Metadata');
  const xmp = meta instanceof PDFRawStream ? new TextDecoder().decode(decodePDFRawStream(meta).decode()) : '';
  // PDF/X-4 is identified in the metadata, PDF/X-1a in Info alone.
  rule(old || xmp.includes('<pdfxid:GTS_PDFXVersion>PDF/X-4<'), 'version in the metadata');
  rule(old || ['xmp:CreateDate', 'xmp:ModifyDate', 'xmp:MetadataDate', 'xmpMM:DocumentID', 'xmpMM:VersionID', 'xmpMM:RenditionClass', 'pdf:Trapped', 'dc:title'].every((k) => xmp.includes(`<${k}>`)), 'properties of the metadata');
  const intents = get(pdf.catalog, 'OutputIntents');
  const press = (intents instanceof PDFArray ? intents.asArray().map(at) : []).filter((d): d is PDFDict => d instanceof PDFDict && get(d, 'S') === n('GTS_PDFX'));
  rule(press.length === 1, 'one output intent');
  for (const d of press) {
    rule(get(d, 'OutputConditionIdentifier') && get(d, 'Info'), 'name of the printing condition');
    const profile = get(d, 'DestOutputProfile');
    rule(profile instanceof PDFRawStream && String(profile.dict.get(n('N'))) === '4', 'profile of the output intent');
    if (profile instanceof PDFRawStream) {
      const icc = decodePDFRawStream(profile).decode();
      const tag = (from: number) => String.fromCharCode(...icc.slice(from, from + 4));
      rule(tag(12) === 'prtr' && tag(16) === 'CMYK' && icc[8]! <= (old ? 2 : 4), 'class, space and version of the profile');
    }
  }
  const box = (d: PDFDict, key: string) => {
    const a = get(d, key);
    return a instanceof PDFArray ? a.asArray().map((v) => (at(v) as PDFNumber).asNumber()) : undefined;
  };
  const inside = (a?: number[], b?: number[]) => !a || !b || (a[0]! >= b[0]! - 0.01 && a[1]! >= b[1]! - 0.01 && a[2]! <= b[2]! + 0.01 && a[3]! <= b[3]! + 0.01);
  for (const page of pdf.getPages()) {
    const [media, trim, bleed] = ['MediaBox', 'TrimBox', 'BleedBox'].map((k) => box(page.node, k));
    rule(trim && !page.node.has(n('ArtBox')), 'one of TrimBox and ArtBox');
    rule(inside(trim, bleed) && inside(bleed, media) && inside(trim, media), 'boxes inside each other');
    const notes = get(page.node, 'Annots');
    for (const a of notes instanceof PDFArray ? notes.asArray().map(at) : []) {
      if (!(a instanceof PDFDict)) continue;
      const r = box(a, 'Rect');
      const outer = bleed ?? trim ?? media;
      const apart = r && outer && (r[2]! <= outer[0]! || r[0]! >= outer[2]! || r[3]! <= outer[1]! || r[1]! >= outer[3]!);
      rule(apart || ['/PrinterMark', '/TrapNet'].includes(String(get(a, 'Subtype'))), 'no annotation inside the bleed');
    }
    rule(!page.node.has(n('AA')), 'no actions');
    const group = get(page.node, 'Group');
    if (old) rule(!group, 'no transparency');
    else rule(!(group instanceof PDFDict) || get(group, 'CS'), 'blending space of the pages');
  }
  rule(report.fonts.every((f) => f.embedded), 'fonts in the file');
  rule(!report.color.deviceRgb.vector && !report.color.deviceRgb.images, 'no RGB without a profile');
  if (old) rule(!report.color.rgb, 'no RGB');
  if (old) rule(!report.transparency, 'no transparency');
  rule(!report.form, 'no form');
  rule(!['OpenAction', 'AA'].some((k) => pdf.catalog.has(n(k))) || !/\/S\s*\/(JavaScript|Launch|URI)/.test(tail), 'no actions');
  const names = get(pdf.catalog, 'Names');
  rule(!(names instanceof PDFDict && names.has(n('JavaScript'))), 'no actions');
  const inks = new Map<string, string>();
  for (const [, o] of pdf.context.enumerateIndirectObjects()) {
    const d = o instanceof PDFRawStream ? o.dict : o instanceof PDFDict ? o : undefined;
    if (!d) continue;
    const filter = String(d.get(n('Filter')) ?? '');
    rule(!filter.includes('LZWDecode') && !filter.includes('Crypt'), 'filters allowed');
    rule(!old || !filter.includes('JPXDecode'), 'filters allowed');
    rule(!d.has(n('OPI')) && !d.has(n('Alternates')) && !(o instanceof PDFRawStream && d.has(n('F'))), 'no contents outside the file');
    rule(d.get(n('Subtype')) !== n('PS'), 'no PostScript');
    if (d.get(n('Type')) === n('OCG') && old) rule(false, 'no layers');
    if (o instanceof PDFDict && !d.has(n('Subtype'))) rule(!d.has(n('TR')) && !(d.has(n('TR2')) && d.get(n('TR2')) !== n('Default')) && !d.has(n('HTP')), 'no transfer curves');
    if (old && d.get(n('Interpolate')) === PDFBool.True) rule(false, 'no interpolation');
    // One ink has one alternate over the whole file.
    for (const [, v] of d.entries()) {
      const space = at(v);
      if (!(space instanceof PDFArray) || at(space.get(0)) !== n('Separation') || space.size() < 4) continue;
      const key = String(space.get(1));
      const like = `${String(at(space.get(2)))} ${String(at(space.get(3)))}`;
      rule(!inks.has(key) || inks.get(key) === like, 'one alternate for each ink');
      inks.set(key, like);
    }
  }
  if (!old && get(pdf.catalog, 'OCProperties') instanceof PDFDict) {
    const layers = get(pdf.catalog, 'OCProperties') as PDFDict;
    const base = get(layers, 'D');
    rule(base instanceof PDFDict && get(base, 'Name'), 'name of the layer configuration');
    rule(!(base instanceof PDFDict && base.has(n('AS'))), 'no automatic layers');
  }
  return { standard: report.pdfx ?? 'none', pages: report.pageCount, broken };
}

const [first, ...rest] = process.argv.slice(2);
let bad = 0;
if (first === '--books') {
  const [folder, command, ...args] = rest as [string, string, ...string[]];
  const base = new URL('../../apps/web/public/', import.meta.url).pathname;
  const only = (process.env.ONLY ?? '').split(',');
  const keys = globSync('**/*.postext', { cwd: base }).sort().filter((k) => !k.includes('designs/') && only.some((o) => k.includes(o))).filter((_, i) => i % Number(process.env.EVERY ?? 1) === 0);
  if (!keys.length) throw new Error('No matching books');
  mkdirSync(folder, { recursive: true });
  const offline = process.env.OFFLINE ? ['--offline'] : [];
  const totals: Record<string, { files: number; passed: number }> = {};
  const rules: Record<string, { files: number; first: string }> = {};
  for (const key of keys) for (const standard of ['x1a', 'x4']) {
    const out = join(folder, `${key.replace(/\//g, '_')}.${standard}.pdf`);
    if (existsSync(out)) throw new Error(`Output already exists at ${out}`);
    const run = spawnSync(command, [...args, 'pdf', base + key, ...offline, '--pdfx', standard, '--pdfa', 'none', '--pdfua', 'none', '-o', out], { encoding: 'utf8' });
    const total = (totals[standard] ??= { files: 0, passed: 0 });
    if (run.error) throw run.error;
    total.files++;
    if (standard === 'x4' && total.files % 50 === 0) console.error(total.files, 'books');
    const found = run.status === 0 ? await check(readFileSync(out)) : { standard: '', broken: [`not written: ${run.stderr.trim().slice(-200)}`] };
    const broken = found.broken;
    // The rules are those of the standard the file names: it must be the one asked for.
    if (found.standard && found.standard !== (standard === 'x1a' ? 'PDF/X-1a:2003' : 'PDF/X-4')) broken.push('the standard asked for');
    rmSync(out, { force: true });
    if (!broken.length) total.passed++;
    else bad++;
    for (const b of broken) (rules[`${standard} ${b}`] ??= { files: 0, first: key }).files++;
  }
  console.log(JSON.stringify({ books: keys.length, totals, rules }, null, 1));
} else for (const file of [first!, ...rest]) {
  const found = await check(readFileSync(file));
  bad += found.broken.length;
  console.log(JSON.stringify({ file, ...found }));
}
process.exitCode = bad ? 1 : 0;
