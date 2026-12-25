import { describe, expect, it, vi } from 'vitest';
import { SessionError, SessionLibrary, SESSION_PROTOCOL } from '../session/index.js';
import type { SessionABI } from '../session/index.js';

// Simulate growth on BOTH prepare and dispatch. The integration suite uses
// the actual artifacts and compares complete replies in five environments.
function echo(): SessionABI {
  const memory = new WebAssembly.Memory({ initial: 1 });
  let size = 0;
  let length = 0;
  return {
    memory,
    px_version: () => SESSION_PROTOCOL,
    px_new: () => 1,
    px_prepare(_, bytes) {
      size = bytes;
      memory.grow(1);
      return 8;
    },
    px_call(_, header) {
      memory.grow(1);
      const input = new Uint8Array(memory.buffer, 8, size);
      const command = JSON.parse(new TextDecoder().decode(input.subarray(0, header)));
      expect(command).toEqual({ op: 'echo', version: 1 });
      input.copyWithin(0, header);
      length = size - header;
      return 1;
    },
    px_len: () => length,
    px_data: () => 8,
    px_close: () => 1,
  };
}

describe('postext/session', () => {
  it('requires an explicit module with the correct protocol', () => {
    expect(() => new SessionLibrary(undefined)).toThrow(SessionError);
    expect(() => new SessionLibrary({ ...echo(), px_version: () => 2 })).toThrow(/ABI 1/);
  });
  it('preserves aliased inputs on growth and copies replies before releasing memory', () => {
    const api = echo();
    const session = new SessionLibrary(api).session();
    const source = new Uint8Array(api.memory.buffer, 16, 5);
    source.set([0, 1, 128, 254, 255]);
    const captured = session.request<Uint8Array>('echo', {op: 'edit', version: 5}, source);
    expect(session.request('echo')).toEqual(new Uint8Array());
    session.close();
    session.close();
    expect(captured).toEqual(new Uint8Array([0, 1, 128, 254, 255]));
    expect(() => session.compose()).toThrow(/closed/);
  });
  it('addresses one line and sends the requested revision for aligned fields', () => {
    const session = new SessionLibrary(echo()).session();
    try {
      const send = vi.spyOn(session, 'request').mockReturnValue([]);
      expect(session.tabs(1, 5, 3)).toEqual([]);
      expect(send).toHaveBeenLastCalledWith('tabs', { page: 1, fragment: 5, line: 3, revision: 0 });
      session.tabs(0, 7, 2, 9);
      expect(send).toHaveBeenLastCalledWith('tabs', { page: 0, fragment: 7, line: 2, revision: 9 });
    } finally { session.close(); }
  });
  it('only requests glyph detail for a prediction when selected', () => {
    const session = new SessionLibrary(echo()).session();
    try {
      const send = vi.spyOn(session, 'request').mockReturnValue(null);
      const edit = { chapter: 1, start: 2, end: 4, text: '？！' };
      const bytes = new TextEncoder().encode(edit.text);
      const fields = { chapter: 1, start: 2, end: 4, revision: 0, unit: 'utf16' };
      expect(session.preview(edit)).toBeNull();
      expect(send).toHaveBeenLastCalledWith('preview', fields, bytes);
      session.preview({ ...edit, unit: 'utf8', revision: 7 }, true);
      expect(send).toHaveBeenLastCalledWith('preview', { ...fields, glyphs: true, unit: 'utf8', revision: 7 }, bytes);
    } finally { session.close(); }
  });
  it('checks the revision of an individual ruby request', () => {
    const session = new SessionLibrary(echo()).session();
    try {
      const send = vi.spyOn(session, 'request').mockReturnValue([]);
      expect(session.readings(2, 1, 0)).toEqual([]);
      expect(send).toHaveBeenLastCalledWith('readings', { page: 2, fragment: 1, line: 0, revision: 0 });
      session.readings(1, 0, 3, 5);
      expect(send).toHaveBeenLastCalledWith('readings', { page: 1, fragment: 0, line: 3, revision: 5 });
    } finally { session.close(); }
  });
  it('keeps design data opt-in and guards a request by revision', () => {
    const session = new SessionLibrary(echo()).session();
    try {
      const send = vi.spyOn(session, 'request').mockReturnValue(null);
      session.page(4);
      expect(send).toHaveBeenLastCalledWith('page', { page: 4, glyphs: false });
      session.page(4, true, true);
      expect(send).toHaveBeenLastCalledWith('page', { page: 4, glyphs: true, designs: true, revision: 0 });
      session.pageDesign(4, false, 8);
      expect(send).toHaveBeenLastCalledWith('pageDesign', { page: 4, glyphs: false, revision: 8 });
      session.contentInConfig();
      expect(send).toHaveBeenLastCalledWith('contentInConfig', { revision: 0 });
      const config = { header: { elements: [] } }, metadata = { title: 'Tides' };
      session.contentInConfig(config, metadata);
      expect(send).toHaveBeenLastCalledWith('contentInConfig', { config, metadata });
      expect(() => session.contentInConfig(undefined, metadata)).toThrow(/requires a configuration/);
    } finally { session.close(); }
  });
  it('guards a single finding by revision and requests content separately from press checks', () => {
    const session = new SessionLibrary(echo()).session();
    try {
      const send = vi.spyOn(session, 'request').mockReturnValue(null);
      session.unknownConfigKeys();
      expect(send).toHaveBeenLastCalledWith('unknownConfigKeys', { revision: 0 });
      const config = { bodyText: { fontSzie: 15 } };
      session.unknownConfigKeys(config);
      expect(send).toHaveBeenLastCalledWith('unknownConfigKeys', { config });
      expect(session.diagnostic(8)).toBeNull();
      expect(send).toHaveBeenLastCalledWith('diagnostic', { index: 8, revision: 0 });
      session.diagnostic(2, 4);
      expect(send).toHaveBeenLastCalledWith('diagnostic', { index: 2, revision: 4 });
      session.openProject([], { bundleMedia: true });
      expect(send).toHaveBeenLastCalledWith('open', { kind: 'project', bundleMedia: true });
      session.video(2, 4);
      expect(send).toHaveBeenLastCalledWith('video', { page: 2, fragment: 4, revision: 0 });
      session.video(2, 4, 3);
      expect(send).toHaveBeenLastCalledWith('video', { page: 2, fragment: 4, revision: 3 });
      session.markupNotices();
      expect(send).toHaveBeenLastCalledWith('markupNotices', { revision: 0 });
      session.markupNotices(2);
      expect(send).toHaveBeenLastCalledWith('markupNotices', { revision: 2 });
      session.lineNotices();
      expect(send).toHaveBeenLastCalledWith('lineNotices', { revision: 0 });
      session.nameNotices(2);
      expect(send).toHaveBeenLastCalledWith('nameNotices', { revision: 2 });
      session.writtenNotices();
      expect(send).toHaveBeenLastCalledWith('writtenNotices', { revision: 0 });
      session.contentsNotices();
      expect(send).toHaveBeenLastCalledWith('contentsNotices', { revision: 0 });
      session.settingNotices(2);
      expect(send).toHaveBeenLastCalledWith('settingNotices', { revision: 2 });
      session.columnNotices();
      expect(send).toHaveBeenLastCalledWith('columnNotices', { revision: 0 });
      session.columnNotices(2);
      expect(send).toHaveBeenLastCalledWith('columnNotices', { revision: 2 });
      session.sliceNotices();
      expect(send).toHaveBeenLastCalledWith('sliceNotices', { revision: 0 });
      session.furnitureNotices();
      expect(send).toHaveBeenLastCalledWith('furnitureNotices', { revision: 0 });
      session.overlapNotices();
      expect(send).toHaveBeenLastCalledWith('overlapNotices', { revision: 0 });
      session.contentNotices();
      expect(send).toHaveBeenLastCalledWith('contentNotices', { revision: 0 });
      session.contentNotices(2);
      expect(send).toHaveBeenLastCalledWith('contentNotices', { revision: 2 });
      session.mediaNotices();
      expect(send).toHaveBeenLastCalledWith('mediaNotices', { revision: 0 });
      session.mediaNotices(2);
      expect(send).toHaveBeenLastCalledWith('mediaNotices', { revision: 2 });
      session.preflight();
      expect(send).toHaveBeenLastCalledWith('preflight', {});
      session.preflight({ includeContent: true });
      expect(send).toHaveBeenLastCalledWith('preflight', { includeContent: true });
    } finally { session.close(); }
  });
  it('rejects surrogate truncation and reentrant calls before they touch native memory', () => {
    const session = new SessionLibrary(echo()).session();
    try {
      expect(() => session.open('bad\ud800')).toThrow(/UTF-16/);
      expect(() => session.edit({chapter: 0, start: 0, end: 0, text: '\udfff'})).toThrow(/UTF-16/);
      expect(() => session.request('echo', {get x() { session.close(); return 1; }})).toThrow(/in progress/);
      expect(session.request('echo')).toEqual(new Uint8Array());
    } finally { session.close(); }
  });
});
