// The font folders of the operating system and of its user (#2432), read
// with --system-fonts. A build never reads them unasked, so a book lays out
// the same in a container, a CI runner and the author's machine; asked, they
// are looked in after the folders --font-dir gives.
//
// On Windows a font installed with right-click › Install lands in the
// user's own folder, %LOCALAPPDATA%\Microsoft\Windows\Fonts, and only one
// installed "for all users" in C:\Windows\Fonts: both are read.

import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, win32 } from 'node:path';

/** Where the system and the user keep their fonts. */
export interface SystemFontPlace {
  platform?: NodeJS.Platform;
  env?: Readonly<Record<string, string | undefined>>;
  home?: string;
}

/** The font folders of `platform`, in the order they are looked in: the
 *  user's first, then the system's. Folders that do not exist are kept:
 *  {@link systemFontDirs} drops them. */
export function systemFontFolders(place: SystemFontPlace = {}): string[] {
  const platform = place.platform ?? process.platform;
  const env = place.env ?? process.env;
  const home = place.home ?? homedir();
  if (platform === 'win32') {
    const local = env.LOCALAPPDATA ?? (env.USERPROFILE ? win32.join(env.USERPROFILE, 'AppData', 'Local') : undefined);
    const windir = env.WINDIR ?? env.SystemRoot ?? 'C:\\Windows';
    return [...(local ? [win32.join(local, 'Microsoft', 'Windows', 'Fonts')] : []), win32.join(windir, 'Fonts')];
  }
  if (platform === 'darwin') return [join(home, 'Library', 'Fonts'), '/Library/Fonts', '/System/Library/Fonts'];
  const data = env.XDG_DATA_HOME ?? join(home, '.local', 'share');
  return [join(data, 'fonts'), join(home, '.fonts'), '/usr/local/share/fonts', '/usr/share/fonts'];
}

/** {@link systemFontFolders} that exist on this machine. */
export function systemFontDirs(place: SystemFontPlace = {}, exists: (dir: string) => boolean = existsSync): string[] {
  return systemFontFolders(place).filter((dir) => exists(dir));
}

/** What to try when a family is found nowhere: the font folders of the
 *  system, or the one Windows installs a user's fonts in. */
export function missingFontHint(systemFonts: boolean, platform: NodeJS.Platform = process.platform): string {
  if (systemFonts) return 'add it with --font-dir';
  if (platform === 'win32') return 'add it with --font-dir, or read the installed fonts with --system-fonts (a font installed with right-click › Install is in --font-dir "%LOCALAPPDATA%\\Microsoft\\Windows\\Fonts")';
  return 'add it with --font-dir, or read the installed fonts with --system-fonts';
}
