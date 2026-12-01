import { describe, expect, it } from 'vitest';
import { accountText, parseSharedLink, reviewAuthorOf, sharedLinkServer, sharedLinkStep, withoutSharedLink } from './sharedLink.js';

// The work table's link to open a shared book: what the fragment asks,
// checked, and what the Sandbox does for it.

const PID = 'p_0123456789abcdef';

describe('reading the link', () => {
  it('asks nothing when the fragment does not carry it', () => {
    expect(parseSharedLink('')).toEqual({ kind: 'none' });
    expect(parseSharedLink('#project=abc&chapter=2')).toEqual({ kind: 'none' });
    expect(parseSharedLink('#sharedx=1&servers=2')).toEqual({ kind: 'none' });
  });

  it('takes the project and the server, encoded or not, and keeps the rest of the fragment', () => {
    expect(parseSharedLink(`#shared=${PID}&server=http://127.0.0.1:8752`)).toEqual({
      kind: 'open', target: { url: 'http://127.0.0.1:8752', projectId: PID }, hash: '',
    });
    expect(parseSharedLink(`#view=canvas&shared=${PID}&server=${encodeURIComponent('https://libros.example.org/api/')}&chapter=3`)).toEqual({
      kind: 'open', target: { url: 'https://libros.example.org/api', projectId: PID }, hash: '#view=canvas&chapter=3',
    });
  });

  it('ignores a link whose project or server is not right, and still takes it out', () => {
    const bad = [
      `#shared=${PID}`,
      'server=http://srv',
      '#shared=p_123&server=http://srv',
      `#shared=${PID.toUpperCase()}&server=http://srv`,
      `#shared=${PID}x&server=http://srv`,
      `#shared=${PID}&server=javascript:alert(1)`,
      `#shared=${PID}&server=ftp://srv`,
      `#shared=${PID}&server=http://ana:secreto@srv`,
      `#shared=${PID}&server=http://ana@srv`,
      `#shared=${PID}&server=%E0%A4%A`,
      `#shared=${PID}&server=`,
    ];
    for (const hash of bad) expect(parseSharedLink(hash), hash).toEqual({ kind: 'invalid', hash: '' });
    expect(parseSharedLink('#page=4&shared=nada')).toEqual({ kind: 'invalid', hash: '#page=4' });
  });
});

describe('reviewing one person’s suggestions', () => {
  const ACC = 'c_0123456789abcdef';
  it('takes the account to review, and takes it out of the fragment', () => {
    expect(parseSharedLink(`#shared=${PID}&server=http://srv&revisar=${ACC}&chapter=2`)).toEqual({
      kind: 'open', target: { url: 'http://srv', projectId: PID, review: ACC }, hash: '#chapter=2',
    });
    expect(withoutSharedLink(`#revisar=${ACC}&page=3`)).toBe('#page=3');
  });

  it('ignores an account that is not right, the book still opening', () => {
    for (const bad of ['', 'c_123', ACC.toUpperCase(), `${ACC}0`, 'p_0123456789abcdef', '%E0%A4%A']) {
      expect(parseSharedLink(`#shared=${PID}&server=http://srv&revisar=${bad}`), bad).toEqual({
        kind: 'open', target: { url: 'http://srv', projectId: PID }, hash: '',
      });
    }
  });

  it('filters by it to the editor in charge only', () => {
    const target = { url: 'http://srv', projectId: PID, review: ACC };
    expect(reviewAuthorOf(target, 'jefe')).toBe(ACC);
    for (const role of ['diseno', 'correccion', 'lectura'] as const) expect(reviewAuthorOf(target, role)).toBeNull();
    expect(reviewAuthorOf({ url: 'http://srv', projectId: PID }, 'jefe')).toBeNull();
  });
});

describe('checking the server', () => {
  it('takes http and https without credentials, as the connection keeps them', () => {
    expect(sharedLinkServer(' https://srv.example/ ')).toBe('https://srv.example');
    expect(sharedLinkServer('http://srv:8710/postext//')).toBe('http://srv:8710/postext');
    expect(sharedLinkServer('https://user:pw@srv')).toBeNull();
    expect(sharedLinkServer('data:text/html,x')).toBeNull();
    expect(sharedLinkServer('srv.example')).toBeNull();
  });
});

describe('taking the link out of the fragment', () => {
  it('leaves the rest as it was', () => {
    expect(withoutSharedLink(`#shared=${PID}&server=x`)).toBe('');
    expect(withoutSharedLink(`#project=a%20b&shared=${PID}&lang=es&server=x`)).toBe('#project=a%20b&lang=es');
    expect(withoutSharedLink('#chapter=2')).toBe('#chapter=2');
  });
});

describe('what to do', () => {
  const target = { url: 'http://127.0.0.1:8752', projectId: PID };
  it('opens with a session on that server, asks to connect without one, and to leave another server first', () => {
    expect(sharedLinkStep(target, { url: 'http://127.0.0.1:8752' })).toBe('open');
    expect(sharedLinkStep(target, null)).toBe('connect');
    expect(sharedLinkStep(target, { url: 'http://localhost:8752' })).toBe('otherServer');
  });
});

describe('a link for one account', () => {
  const ACC = 'c_0123456789abcdef';
  const OTHER = 'c_fedcba9876543210';
  const target = { url: 'http://srv', projectId: PID, account: ACC };

  it('takes the account it is for, with the one to review, and takes them out of the fragment', () => {
    expect(parseSharedLink(`#shared=${PID}&server=http://srv&cuenta=${ACC}&revisar=${OTHER}&page=2`)).toEqual({
      kind: 'open', target: { url: 'http://srv', projectId: PID, review: OTHER, account: ACC }, hash: '#page=2',
    });
    expect(withoutSharedLink(`#cuenta=${ACC}&page=3`)).toBe('#page=3');
  });

  it('ignores an account that is not right', () => {
    for (const bad of ['', 'c_123', ACC.toUpperCase(), `${ACC}0`, PID, '%E0%A4%A']) {
      expect(parseSharedLink(`#shared=${PID}&server=http://srv&cuenta=${bad}`), bad).toEqual({
        kind: 'open', target: { url: 'http://srv', projectId: PID }, hash: '',
      });
    }
  });

  it('opens with a session of that account, and asks to change with another', () => {
    expect(sharedLinkStep(target, { url: 'http://srv', account: { id: ACC } })).toBe('open');
    expect(sharedLinkStep(target, { url: 'http://srv', account: { id: OTHER } })).toBe('otherAccount');
    expect(sharedLinkStep(target, { url: 'http://srv' })).toBe('otherAccount');
    expect(sharedLinkStep(target, null)).toBe('connect');
    expect(sharedLinkStep(target, { url: 'http://other', account: { id: ACC } })).toBe('otherServer');
  });

  it('changes nothing without one', () => {
    expect(sharedLinkStep({ url: 'http://srv', projectId: PID }, { url: 'http://srv', account: { id: OTHER } })).toBe('open');
  });

  it('says who the session is', () => {
    expect(accountText({ nombre: 'Ana', correo: 'ana@example.org' })).toBe('Ana (ana@example.org)');
    expect(accountText({ nombre: 'Ana' })).toBe('Ana');
    expect(accountText({ nombre: 'Ana', correo: ' ' })).toBe('Ana');
  });
});
