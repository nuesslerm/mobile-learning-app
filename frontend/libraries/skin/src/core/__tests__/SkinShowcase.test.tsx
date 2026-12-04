import { describe, expect, it } from 'vitest';

import { SHOWCASE_CATALOG, SHOWCASE_GROUPS } from '../showcase/catalog';

describe('showcase catalog', () => {
  it('Given SHOWCASE_GROUPS and SHOWCASE_CATALOG, When checked for completeness, Then every group is populated and every id is unique', () => {
    const groupIds = new Set(SHOWCASE_GROUPS.map((g) => g.id));
    expect(SHOWCASE_CATALOG.length).toBeGreaterThanOrEqual(24);
    expect(new Set(SHOWCASE_CATALOG.map((item) => item.id)).size).toBe(SHOWCASE_CATALOG.length);
    expect(SHOWCASE_CATALOG.every((item) => groupIds.has(item.group))).toBe(true);
    for (const group of SHOWCASE_GROUPS) {
      expect(SHOWCASE_CATALOG.some((item) => item.group === group.id)).toBe(true);
    }
  });
});
