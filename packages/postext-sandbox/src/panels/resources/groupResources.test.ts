// The Resources panel keyed its type groups by display name, so a book with
// two types of the same name ("Icono" twice) gave React two sections with one
// key (#1927). Groups now carry the type id as their key.

import { describe, expect, it } from 'vitest';
import type { Resource, ResourceType } from 'postext';
import { groupResources, UNTYPED_GROUP_KEY } from './groupResources.js';

const type = (id: string, name: string) => ({ id, name }) as ResourceType;
const res = (id: string, typeId: string) => ({ id, typeId }) as Resource;

describe('groupResources', () => {
  it('keeps two same-named types apart, each keyed by its id', () => {
    const groups = groupResources(
      [res('a', 'icon-1'), res('b', 'icon-2'), res('c', 'icon-1')],
      [type('icon-1', 'Icono'), type('icon-2', 'Icono')],
      'Untyped',
    );
    expect(groups.map((g) => [g.key, g.name, g.items.map((r) => r.id)])).toEqual([
      ['icon-1', 'Icono', ['a', 'c']],
      ['icon-2', 'Icono', ['b']],
    ]);
    expect(new Set(groups.map((g) => g.key)).size).toBe(groups.length);
  });

  it('puts resources of unknown types in one untyped group', () => {
    const groups = groupResources([res('a', 'gone'), res('b', 'also-gone')], [], 'Untyped');
    expect(groups).toEqual([{ key: UNTYPED_GROUP_KEY, name: 'Untyped', items: [res('a', 'gone'), res('b', 'also-gone')] }]);
  });
});
