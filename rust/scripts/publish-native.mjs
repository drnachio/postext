// A fresh file identity matters for mapped executables. Overwriting the
// old inode can invalidate pages in a live process on macOS (#2459).
import {copyFileSync, mkdtempSync, renameSync, rmSync} from 'node:fs';
import {dirname, join} from 'node:path';

export function publishNative(source, destination) {
  const staging = mkdtempSync(join(dirname(destination), '.postext-native-'));
  try {
    const next = join(staging, 'addon.node');
    copyFileSync(source, next);
    renameSync(next, destination);
  } finally {
    rmSync(staging, {recursive: true, force: true});
  }
}
