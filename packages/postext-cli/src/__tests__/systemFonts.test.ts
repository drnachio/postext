// The system's font folders (#2432): read only with --system-fonts, the
// Windows user folder first, and the missing-font warning pointing to it.
import { describe, expect, it } from 'bun:test';
import { missingFontHint, systemFontDirs, systemFontFolders } from '../fonts/systemFonts';
import { fontOptionsOf } from '../session';
import { Options } from '../args';
import { resolveFonts } from '../fonts';
import type { Book } from '../input';
import type { Reporter } from '../log';

describe('system font folders (#2432)', () => {
  it('reads the Windows user folder before the system one', () => {
    const dirs = systemFontFolders({ platform: 'win32', env: { LOCALAPPDATA: 'C:\\Users\\ana\\AppData\\Local', WINDIR: 'C:\\Windows' }, home: 'C:\\Users\\ana' });
    expect(dirs).toEqual(['C:\\Users\\ana\\AppData\\Local\\Microsoft\\Windows\\Fonts', 'C:\\Windows\\Fonts']);
    // Without LOCALAPPDATA, from the profile.
    expect(systemFontFolders({ platform: 'win32', env: { USERPROFILE: 'C:\\Users\\ana' } })[0]).toBe('C:\\Users\\ana\\AppData\\Local\\Microsoft\\Windows\\Fonts');
  });

  it('reads the macOS and Linux folders, the user first', () => {
    expect(systemFontFolders({ platform: 'darwin', env: {}, home: '/Users/ana' })).toEqual(['/Users/ana/Library/Fonts', '/Library/Fonts', '/System/Library/Fonts']);
    expect(systemFontFolders({ platform: 'linux', env: {}, home: '/home/ana' })).toEqual(['/home/ana/.local/share/fonts', '/home/ana/.fonts', '/usr/local/share/fonts', '/usr/share/fonts']);
    expect(systemFontFolders({ platform: 'linux', env: { XDG_DATA_HOME: '/data' }, home: '/home/ana' })[0]).toBe('/data/fonts');
  });

  it('keeps only the folders that exist', () => {
    expect(systemFontDirs({ platform: 'darwin', env: {}, home: '/h' }, (d) => d === '/Library/Fonts')).toEqual(['/Library/Fonts']);
  });

  it('adds them to the font folders only when asked', () => {
    expect(fontOptionsOf(new Options({ 'font-dir': ['a'] } as never)).fontDirs).toEqual(['a']);
    const asked = fontOptionsOf(new Options({ 'font-dir': ['a'], 'system-fonts': true } as never));
    expect(asked.fontDirs[0]).toBe('a');
    expect(asked.systemFonts).toBe(true);
    expect(asked.fontDirs.slice(1)).toEqual(systemFontDirs());
  });

  it('points a Windows user to the folder Install puts fonts in', () => {
    expect(missingFontHint(false, 'win32')).toContain('%LOCALAPPDATA%\\Microsoft\\Windows\\Fonts');
    expect(missingFontHint(false, 'win32')).toContain('--system-fonts');
    expect(missingFontHint(false, 'linux')).toContain('--system-fonts');
    expect(missingFontHint(true, 'win32')).toBe('add it with --font-dir');
  });

  it('names the flag when a family is found nowhere', async () => {
    const messages: string[] = [];
    const reporter = { warn: (w: { message: string }) => messages.push(w.message), info() {}, time: async (_: string, f: () => unknown) => f() } as unknown as Reporter;
    const missing = { kind: 'folder', name: 'probe', id: 'probe', locale: 'en', resources: [], files: new Map(), watchPaths: [], config: { bodyText: { fontFamily: 'Nowhere Sans 2432' } }, chapters: [{ title: 'One', markdown: 'Text.' }], fonts: [] } as unknown as Book;
    await resolveFonts(missing, { fontDirs: [], offline: true }, reporter);
    expect(messages.some((m) => m.includes('Nowhere Sans 2432') && m.includes('--system-fonts'))).toBe(true);
  });
});
