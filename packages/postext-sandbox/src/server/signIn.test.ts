import { describe, expect, it } from 'vitest';
import { needsSignIn } from './signIn.js';

// A book linked to a server, and whether this browser can talk to it.

describe('asking to sign in for a linked book', () => {
  const link = { url: 'http://srv' };

  it('asks when there is no session, or the session is with another server', () => {
    expect(needsSignIn(link, null)).toBe(true);
    expect(needsSignIn(link, { url: 'http://srv', token: '' })).toBe(true);
    expect(needsSignIn(link, { url: 'http://other', token: 't' })).toBe(true);
  });

  it('does not with a session on that server', () => {
    expect(needsSignIn(link, { url: 'http://srv', token: 't' })).toBe(false);
  });

  it('says nothing for a book with no link', () => {
    expect(needsSignIn(null, null)).toBe(false);
    expect(needsSignIn(undefined, { url: 'http://srv', token: 't' })).toBe(false);
  });
});
