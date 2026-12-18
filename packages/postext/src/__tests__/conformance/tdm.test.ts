import { describe, it, expect } from 'vitest';
import { readTdm } from '../../conformance/tdm.js';

// #2413: the front matter's TDMRep declaration.
describe('readTdm', () => {
  it('reads a reservation and its policy', () => {
    expect(readTdm({ tdm: { reservation: 1, policy: 'https://example.com/tdm.json' } })).toEqual({ reservation: 1, policy: 'https://example.com/tdm.json' });
    expect(readTdm({ tdm: { reservation: '1' } })).toEqual({ reservation: 1 });
    expect(readTdm({ tdm: { reservation: true } })).toEqual({ reservation: 1 });
    expect(readTdm({ tdm: { reservation: 0 } })).toEqual({ reservation: 0 });
  });

  it('takes the shorthand tdm: 1', () => {
    expect(readTdm({ tdm: 1 })).toEqual({ reservation: 1 });
    expect(readTdm({ tdm: '0' })).toEqual({ reservation: 0 });
  });

  it('drops a policy beside 0, and one that is not an http(s) address', () => {
    expect(readTdm({ tdm: { reservation: 0, policy: 'https://example.com/tdm.json' } })).toEqual({ reservation: 0 });
    expect(readTdm({ tdm: { reservation: 1, policy: 'javascript:alert(1)' } })).toEqual({ reservation: 1 });
    expect(readTdm({ tdm: { reservation: 1, policy: 'not a url' } })).toEqual({ reservation: 1 });
  });

  it('leaves out a reservation TDMRep does not define', () => {
    expect(readTdm({})).toBeUndefined();
    expect(readTdm(undefined)).toBeUndefined();
    expect(readTdm({ tdm: { reservation: 2 } })).toBeUndefined();
    expect(readTdm({ tdm: { policy: 'https://example.com/tdm.json' } })).toBeUndefined();
    expect(readTdm({ tdm: 'yes' })).toBeUndefined();
    expect(readTdm({ tdm: [1] })).toBeUndefined();
  });
});
