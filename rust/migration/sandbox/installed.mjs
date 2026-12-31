// An installed worker runs on its own thread. The checkout can prepare
// fixtures on the host. The thread sees only the files of the npm package.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isMainThread, parentPort, Worker, workerData } from 'node:worker_threads';

export const exported = (directory, subpath) => {
  const pkg = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8'));
  assert.equal(pkg.name, 'postext');
  return pathToFileURL(join(directory, pkg.exports[subpath].default));
};

if (!isMainThread) {
  globalThis.fetch = async () => { throw new Error('an installed offline worker cannot fetch dependencies'); };
  globalThis.self = {
    addEventListener(event, listener) {
      assert.equal(event, 'message');
      parentPort.on('message', data => listener({ data }));
    },
    postMessage: (data, transfers) => parentPort.postMessage(data, transfers),
    close: () => parentPort.close(),
  };
  await import(exported(workerData, './worker/entry'));
}

export async function installed(directory) {
  const { createLayoutWorker, packagedLayoutModule, packagedLayoutId } = await import(exported(directory, './worker'));
  const sessionWasm = await packagedLayoutModule();
  assert.ok(sessionWasm instanceof WebAssembly.Module);
  assert.match(packagedLayoutId, /^[0-9a-f]{16}$/);
  const thread = new Worker(new URL(import.meta.url), { workerData: directory });
  const worker = {
    addEventListener(event, listener) {
      thread.on(event, event === 'message' ? data => listener({ data }) : listener);
    },
    postMessage: (...args) => thread.postMessage(...args),
    terminate: () => thread.terminate(),
  };
  const handle = createLayoutWorker({ worker });
  async function fresh() {
    const status = await handle.useEngine('native', { sessionWasm, packagedId: packagedLayoutId });
    assert.deepEqual(status, { engine: 'native' });
  }
  async function finish() {
    const status = await handle.useEngine('typescript');
    assert.equal(status.engine, 'native');
    assert.match(status.reason, /checkout/);
    await thread.terminate();
  }
  return { handle, fresh, finish };
}
