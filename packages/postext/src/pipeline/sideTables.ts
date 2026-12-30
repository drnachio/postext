// Shared renderer data needs registration only for reference checkpoints.
import { packagedLayout } from '../knuthPlass/wasm/target.js';

/** A table another module keeps by an object of the document. */
export type SideTable = WeakMap<object, unknown> | WeakSet<object>;

export const sideTables: { name: string; table: SideTable }[] = [];

/** Name a side table kept by objects of the document being built: a
 *  checkpoint copies the entries of the objects it copies. Returns the
 *  table. */
export function passSideTable<T extends SideTable>(name: string, table: T): T {
  if (!packagedLayout) sideTables.push({ name, table });
  return table;
}
