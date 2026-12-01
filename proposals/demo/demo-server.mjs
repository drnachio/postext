#!/usr/bin/env node
// A tiny, simulated stand-in for the shared-projects server, only to try
// the three screens of this preview (designer, proofreader, editor in
// charge) on one machine. Not our real server: everything is kept in
// memory and forgotten on exit, any origin may call it, passwords are
// plain. It speaks the part of the contract the Sandbox uses
// (packages/postext-sandbox/src/server/client.ts), with the field names in
// Spanish as our server has them.
//
//   node proposals/demo/demo-server.mjs [--port 8795] [--sandbox http://localhost:3000/es/sandbox]
//
// No dependencies: node:http, node:zlib and node:crypto (Node 22 or later).

import { createServer } from 'node:http';
import { readFileSync } from 'node:fs';
import { inflateRawSync, crc32 } from 'node:zlib';
import { randomBytes } from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const args = process.argv.slice(2);
const arg = (name, fallback) => {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
};
const PORT = Number(arg('--port', '8795'));
const SANDBOX = arg('--sandbox', 'http://localhost:3000/es/sandbox');
const SERVER = `http://127.0.0.1:${PORT}`;
const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SAMPLE = join(ROOT, 'apps/web/public/cookbook/book-from-chapters/es/book-from-chapters.postext');

// ── Zip, just enough to read a .postext and write one back ──────────────

function readZip(buf) {
  let eocd = buf.length - 22;
  while (eocd >= 0 && buf.readUInt32LE(eocd) !== 0x06054b50) eocd--;
  if (eocd < 0) throw new Error('not a zip');
  const count = buf.readUInt16LE(eocd + 10);
  let p = buf.readUInt32LE(eocd + 16);
  const files = new Map();
  for (let i = 0; i < count; i++) {
    const method = buf.readUInt16LE(p + 10);
    const size = buf.readUInt32LE(p + 20);
    const nameLen = buf.readUInt16LE(p + 28);
    const extraLen = buf.readUInt16LE(p + 30);
    const commentLen = buf.readUInt16LE(p + 32);
    const local = buf.readUInt32LE(p + 42);
    const name = buf.toString('utf8', p + 46, p + 46 + nameLen);
    const start = local + 30 + buf.readUInt16LE(local + 26) + buf.readUInt16LE(local + 28);
    const raw = buf.subarray(start, start + size);
    if (!name.endsWith('/')) files.set(name, method === 8 ? inflateRawSync(raw) : Buffer.from(raw));
    p += 46 + nameLen + extraLen + commentLen;
  }
  return files;
}

function writeZip(files) {
  const locals = [];
  const centrals = [];
  let offset = 0;
  for (const [name, data] of files) {
    const n = Buffer.from(name, 'utf8');
    const crc = crc32(data) >>> 0;
    const head = Buffer.alloc(30);
    head.writeUInt32LE(0x04034b50, 0); head.writeUInt16LE(20, 4); head.writeUInt16LE(0x0800, 6);
    head.writeUInt32LE(crc, 14); head.writeUInt32LE(data.length, 18); head.writeUInt32LE(data.length, 22);
    head.writeUInt16LE(n.length, 26);
    locals.push(head, n, data);
    const c = Buffer.alloc(46);
    c.writeUInt32LE(0x02014b50, 0); c.writeUInt16LE(20, 4); c.writeUInt16LE(20, 6); c.writeUInt16LE(0x0800, 8);
    c.writeUInt32LE(crc, 16); c.writeUInt32LE(data.length, 20); c.writeUInt32LE(data.length, 24);
    c.writeUInt16LE(n.length, 28); c.writeUInt32LE(offset, 42);
    centrals.push(c, n);
    offset += 30 + n.length + data.length;
  }
  const cd = Buffer.concat(centrals);
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(files.size, 8); end.writeUInt16LE(files.size, 10);
  end.writeUInt32LE(cd.length, 12); end.writeUInt32LE(offset, 16);
  return Buffer.concat([...locals, cd, end]);
}

const manifestOf = (files) => JSON.parse(files.get('preset.json').toString('utf8'));
const chapterText = (zip, file) => {
  const bytes = readZip(zip).get(file);
  return bytes ? bytes.toString('utf8').replace(/^﻿/, '') : null;
};
const titleOf = (zip, file) => {
  const ch = manifestOf(readZip(zip)).chapters ?? [];
  for (const list of Array.isArray(ch) ? [ch] : Object.values(ch)) for (const c of list) if (c.file === file) return c.title;
  return null;
};

// ── The demo's people, project and book ─────────────────────────────────

const id = (prefix) => `${prefix}_${randomBytes(8).toString('hex')}`;
const now = () => new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');

const PEOPLE = [
  { id: 'c_0000000000000001', nombre: 'Marta (maquetación)', correo: 'maquetacion@demo', papel: 'diseno' },
  { id: 'c_0000000000000002', nombre: 'Carlos (corrección)', correo: 'correccion@demo', papel: 'correccion' },
  { id: 'c_0000000000000003', nombre: 'Elena (jefa de proyecto)', correo: 'jefa@demo', papel: 'jefe' },
  { id: 'c_0000000000000004', nombre: 'Luis (lectura)', correo: 'lectura@demo', papel: 'lectura' },
];
const PASSWORD = 'demo';
const person = (p) => ({ id: p.id, nombre: p.nombre });

const PROJECT = { id: 'p_00000000000000de', nombre: 'Un año de colmenar' };
const sample = readFileSync(SAMPLE);
const revisions = [{ revision: 1, fecha: now(), por: person(PEOPLE[2]), nota: 'Libro de partida', bytes: sample.length, zip: sample }];
const suggestions = [];
const finished = [];
const deliveries = [];
const sessions = new Map();

// A delivery waiting in the inbox: the winter chapter, rewritten outside,
// with its origin stamp, as the tool that keeps the manuscript would send it.
{
  const files = readZip(sample);
  const manifest = manifestOf(files);
  const file = 'chapters/es/03-invierno.md';
  const text = `${files.get(file).toString('utf8').trimEnd()}\n\nEn los días más fríos, la colmena se aprieta en un racimo y las abejas tiemblan para dar calor a la reina.\n`;
  files.set(file, Buffer.from(text, 'utf8'));
  for (const name of [...files.keys()]) if (name.startsWith('chapters/') && name !== file) files.delete(name);
  manifest.chapters = { es: manifest.chapters.es.filter((c) => c.file === file) };
  delete manifest.localized;
  files.set('preset.json', Buffer.from(JSON.stringify(manifest, null, 2)));
  const { createHash } = await import('node:crypto');
  const sha = createHash('sha256').update(text.replace(/\r\n?/g, '\n').trimEnd(), 'utf8').digest('hex');
  files.set('origin.json', Buffer.from(JSON.stringify({
    version: 1, tool: 'Herramienta del manuscrito (demo)', at: now(), book: manifest.id ?? '',
    chapters: [{ file, title: 'Invierno', sha256: sha }], resources: [],
  }, null, 2)));
  const zip = writeZip(files);
  deliveries.push({ id: 'e_0000000000000001', fecha: now(), por: { id: 'c_0000000000000000', nombre: 'Redacción' }, nota: 'Invierno, revisado por el autor', capitulos: [{ file, title: 'Invierno' }], bytes: zip.length, estado: 'pendiente', decision: null, zip });
}

// ── Anchors: as review/anchors.ts finds them ────────────────────────────

function findAnchor(text, a) {
  if (text === null) return null;
  if (text.slice(a.inicio, a.fin) === a.texto && text.slice(a.inicio - a.antes.length, a.inicio) === a.antes && text.slice(a.fin, a.fin + a.despues.length) === a.despues) {
    return { inicio: a.inicio, fin: a.fin };
  }
  const needle = a.antes + a.texto + a.despues;
  const first = text.indexOf(needle);
  if (first < 0 || text.indexOf(needle, first + 1) >= 0) return null;
  const inicio = first + a.antes.length;
  return { inicio, fin: inicio + a.texto.length };
}

// ── HTTP ─────────────────────────────────────────────────────────────────

class Fail extends Error {
  constructor(status, error, mensaje, extra = {}) { super(mensaje); Object.assign(this, { status, error, mensaje, extra }); }
}
const current = () => revisions[revisions.length - 1];
const publicRevision = ({ zip, ...r }) => r;
const publicDelivery = ({ zip, ...d }) => d;
const roleOf = (who) => who.papel;
const must = (who, roles) => {
  if (!roles.includes(roleOf(who))) throw new Fail(403, 'sin_permiso', 'Tu papel en este proyecto no lo permite.');
};

async function body(req) {
  const chunks = [];
  for await (const c of req) chunks.push(c);
  return Buffer.concat(chunks);
}
const json = async (req) => {
  const b = await body(req);
  try { return b.length ? JSON.parse(b.toString('utf8')) : {}; } catch { throw new Fail(400, 'json', 'El cuerpo no es JSON.'); }
};

async function route(req, url) {
  const m = req.method;
  const path = url.pathname;

  if (path === '/' && m === 'GET') return { html: home() };
  if (path === '/api/sesion' && m === 'POST') {
    const { correo, contrasena } = await json(req);
    const who = PEOPLE.find((p) => p.correo === String(correo ?? '').trim().toLowerCase());
    if (!who || contrasena !== PASSWORD) throw new Fail(401, 'credenciales', 'Correo o contraseña incorrectos.');
    const token = randomBytes(24).toString('hex');
    sessions.set(token, who);
    return { status: 201, json: { token, caduca: new Date(Date.now() + 12 * 3600e3).toISOString(), cuenta: { ...person(who), correo: who.correo } } };
  }

  const token = (req.headers.authorization ?? '').replace(/^Bearer\s+/i, '');
  const who = sessions.get(token);
  if (!who) throw new Fail(401, 'sin_sesion', 'Hace falta iniciar sesión.');

  const project = () => ({ ...PROJECT, papel: who.papel, revision: current().revision, actualizado: current().fecha, por: current().por });
  if (path === '/api/sesion' && m === 'DELETE') { sessions.delete(token); return { json: { ok: true } }; }
  if (path === '/api/yo' && m === 'GET') return { json: { cuenta: { ...person(who), correo: who.correo }, proyectos: [project()] } };
  if (path === '/api/proyectos' && m === 'GET') return { json: [project()] };

  const pm = /^\/api\/proyectos\/([^/]+)(\/.*)?$/.exec(path);
  if (!pm || pm[1] !== PROJECT.id) throw new Fail(404, 'no_existe', 'No existe.');
  const rest = pm[2] ?? '';

  if (rest === '/revisiones' && m === 'GET') return { json: [...revisions].reverse().map(publicRevision) };
  if (rest === '/libro' && m === 'GET') {
    const n = url.searchParams.get('revision');
    const r = n ? revisions.find((x) => x.revision === Number(n)) : current();
    if (!r) throw new Fail(404, 'no_existe', 'No existe esa revisión.');
    return { bytes: r.zip, etag: r.revision };
  }
  if (rest === '/libro' && m === 'PUT') {
    must(who, ['diseno', 'jefe']);
    const base = Number(String(req.headers['if-match'] ?? '').replace(/"/g, ''));
    if (base !== current().revision) throw new Fail(409, 'conflicto', `El libro va por la revisión ${current().revision}.`, { revision: current().revision });
    const zip = await body(req);
    try { manifestOf(readZip(zip)); } catch { throw new Fail(422, 'paquete_no_valido', 'No es un .postext.'); }
    const nota = req.headers['x-nota'] ? decodeURIComponent(String(req.headers['x-nota'])) : '';
    const entry = { revision: base + 1, fecha: now(), por: person(who), nota, bytes: zip.length, zip };
    revisions.push(entry);
    return { status: 201, json: publicRevision(entry), etag: entry.revision };
  }

  if (rest === '/sugerencias' && m === 'GET') {
    const estado = url.searchParams.get('estado');
    const rev = url.searchParams.get('revision');
    const target = rev ? revisions.find((x) => x.revision === Number(rev)) : null;
    return {
      json: suggestions.filter((s) => !estado || s.estado === estado).map((s) => {
        if (!target) return s;
        const at = s.revision === target.revision ? { inicio: s.ancla.inicio, fin: s.ancla.fin } : findAnchor(chapterText(target.zip, s.capitulo), s.ancla);
        return { ...s, anclaEnRevision: at ? { revision: target.revision, ...at } : null, desanclada: !at };
      }),
    };
  }
  if (rest === '/sugerencias' && m === 'POST') {
    must(who, ['correccion', 'jefe']);
    const s = await json(req);
    const r = revisions.find((x) => x.revision === s.revision);
    const text = r ? chapterText(r.zip, s.capitulo) : null;
    if (text === null) throw new Fail(422, 'capitulo_desconocido', 'Ese capítulo no está en esa revisión.');
    if (!findAnchor(text, s.ancla)) throw new Fail(422, 'ancla_no_coincide', 'El texto no está donde dice el ancla.');
    if (s.tipo === 'comentario' && !String(s.comentario ?? '').trim()) throw new Fail(400, 'falta_comentario', 'Un comentario necesita texto.');
    const created = {
      id: id('s'), capitulo: s.capitulo, tituloCapitulo: titleOf(r.zip, s.capitulo), revision: s.revision, ancla: s.ancla,
      tipo: s.tipo, nuevo: s.nuevo ?? '', comentario: s.comentario ?? '', estado: 'abierta', autor: person(who), creada: now(), decision: null,
    };
    suggestions.push(created);
    return { status: 201, json: created };
  }
  const sm = /^\/sugerencias\/([^/]+)(\/decision)?$/.exec(rest);
  if (sm) {
    const s = suggestions.find((x) => x.id === sm[1]);
    if (!s) throw new Fail(404, 'no_existe', 'No existe esa sugerencia.');
    if (sm[2] && m === 'POST') {
      must(who, ['jefe']);
      const { decision, nota } = await json(req);
      if (!['aceptada', 'rechazada'].includes(decision)) throw new Fail(400, 'decision', 'Aceptada o rechazada.');
      Object.assign(s, { estado: decision, decision: { por: person(who), fecha: now(), nota: nota ?? '' } });
      return { json: s };
    }
    if (!sm[2] && m === 'PATCH') {
      if (s.autor.id !== who.id || s.estado !== 'abierta') throw new Fail(403, 'sin_permiso', 'Solo su autor, y mientras esté abierta.');
      const p = await json(req);
      if (typeof p.nuevo === 'string') s.nuevo = p.nuevo;
      if (typeof p.comentario === 'string') s.comentario = p.comentario;
      if (p.estado === 'retirada') s.estado = 'retirada';
      return { json: s };
    }
  }
  if (rest === '/sugerencias.csv' && m === 'GET') {
    const q = (v) => `"${String(v ?? '').replace(/"/g, '""')}"`;
    const rows = suggestions.map((s) => [s.id, s.tituloCapitulo, s.revision, s.tipo, s.ancla.texto, s.nuevo, s.comentario, s.estado, s.autor.nombre].map(q).join(','));
    return { bytes: Buffer.from(['id,capitulo,revision,tipo,texto,nuevo,comentario,estado,autor', ...rows].join('\n')), type: 'text/csv; charset=utf-8' };
  }

  if (rest === '/terminadas' && m === 'POST') {
    must(who, ['correccion', 'jefe']);
    const { nota } = await json(req);
    const mine = suggestions.filter((s) => s.autor.id === who.id && s.estado !== 'retirada');
    const notice = { id: id('t'), fecha: now(), por: person(who), papel: who.papel, revision: current().revision, sugerencias: { abiertas: mine.filter((s) => s.estado === 'abierta').length, total: mine.length }, nota: nota ?? '' };
    finished.unshift(notice);
    return { status: 201, json: notice };
  }
  if (rest === '/terminadas' && m === 'GET') {
    const desde = url.searchParams.get('desde');
    return { json: finished.filter((t) => !desde || t.fecha > desde) };
  }
  const tm = /^\/terminadas\/([^/]+)$/.exec(rest);
  if (tm && m === 'DELETE') {
    const i = finished.findIndex((t) => t.id === tm[1]);
    if (i < 0) throw new Fail(404, 'no_existe', 'No existe ese aviso.');
    if (finished[i].por.id !== who.id && who.papel !== 'jefe') throw new Fail(403, 'sin_permiso', 'Solo su autor o la jefa.');
    finished.splice(i, 1);
    return { json: { ok: true } };
  }

  if (rest === '/entregas' && m === 'GET') {
    const estado = url.searchParams.get('estado');
    return { json: deliveries.filter((d) => !estado || d.estado === estado).map(publicDelivery) };
  }
  const em = /^\/entregas\/([^/]+)(\/estado)?$/.exec(rest);
  if (em) {
    const d = deliveries.find((x) => x.id === em[1]);
    if (!d) throw new Fail(404, 'no_existe', 'No existe esa entrega.');
    if (!em[2] && m === 'GET') return { bytes: d.zip };
    if (em[2] && m === 'POST') {
      must(who, ['diseno', 'jefe']);
      const { estado, revision, nota } = await json(req);
      if (!['aplicada', 'descartada'].includes(estado)) throw new Fail(400, 'estado', 'Aplicada o descartada.');
      Object.assign(d, { estado, decision: { por: person(who), fecha: now(), revision: revision ?? d.decision?.revision ?? null, nota: nota ?? '' } });
      return { json: publicDelivery(d) };
    }
  }
  throw new Fail(404, 'no_existe', 'No existe.');
}

// The work table, reduced to one link per person.
function home() {
  const link = (p) => `${SANDBOX}#shared=${PROJECT.id}&server=${encodeURIComponent(SERVER)}&cuenta=${p.id}`;
  const rows = PEOPLE.map((p) => `<tr><td>${p.nombre}</td><td><code>${p.correo}</code></td><td>${p.papel}</td><td><a href="${link(p)}" target="_blank" rel="noopener">Abrir «${PROJECT.nombre}»</a></td></tr>`).join('');
  return `<!doctype html><html lang="es"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Servidor de demostración</title>
<style>body{font:15px/1.5 system-ui,sans-serif;max-width:860px;margin:40px auto;padding:0 16px;color:#1d2027;background:#f5f4f0}table{border-collapse:collapse;width:100%;background:#fff}td,th{border-bottom:1px solid #ddd;padding:8px 10px;text-align:left}code{font-size:13px}@media(prefers-color-scheme:dark){body{background:#14161b;color:#e7e8ec}table{background:#1c1f26}td,th{border-color:#30343e}a{color:#8fa9f0}}</style>
<h1>Servidor de demostración</h1>
<p>En memoria: se olvida todo al pararlo. Contraseña de todas las cuentas: <code>${PASSWORD}</code>. Cada persona en una ventana con su propio almacenamiento (una normal, una privada, otro navegador o un perfil aparte), porque la sesión se guarda en el navegador.</p>
<table><tr><th>Persona</th><th>Correo</th><th>Papel</th><th></th></tr>${rows}</table>
<p>Libro: revisión ${current().revision} · sugerencias: ${suggestions.length} · entregas pendientes: ${deliveries.filter((d) => d.estado === 'pendiente').length} · avisos de terminado: ${finished.length}</p>`;
}

createServer(async (req, res) => {
  const origin = req.headers.origin;
  if (origin) {
    res.setHeader('Access-Control-Allow-Origin', origin);
    res.setHeader('Vary', 'Origin');
    res.setHeader('Access-Control-Allow-Headers', 'Authorization, If-Match, Content-Type, X-Nota');
    res.setHeader('Access-Control-Allow-Methods', 'GET, POST, PUT, PATCH, DELETE, OPTIONS');
    res.setHeader('Access-Control-Expose-Headers', 'ETag');
  }
  if (req.method === 'OPTIONS') { res.writeHead(204).end(); return; }
  const url = new URL(req.url ?? '/', SERVER);
  try {
    const out = await route(req, url);
    if (out.etag !== undefined) res.setHeader('ETag', `"${out.etag}"`);
    if (out.html) res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' }).end(out.html);
    else if (out.bytes) res.writeHead(out.status ?? 200, { 'Content-Type': out.type ?? 'application/zip' }).end(out.bytes);
    else res.writeHead(out.status ?? 200, { 'Content-Type': 'application/json; charset=utf-8' }).end(JSON.stringify(out.json));
    console.log(`${req.method} ${url.pathname}${url.search} ${out.status ?? 200}`);
  } catch (err) {
    const f = err instanceof Fail ? err : new Fail(500, 'interno', String(err?.message ?? err));
    res.writeHead(f.status, { 'Content-Type': 'application/json; charset=utf-8' }).end(JSON.stringify({ error: f.error, mensaje: f.mensaje, ...f.extra }));
    console.log(`${req.method} ${url.pathname}${url.search} ${f.status} ${f.error}`);
  }
}).listen(PORT, '127.0.0.1', () => {
  console.log(`Servidor de demostración en ${SERVER} (en memoria).`);
  console.log(`Abre ${SERVER} para ver las cuentas y los enlaces al Sandbox (${SANDBOX}).`);
});
