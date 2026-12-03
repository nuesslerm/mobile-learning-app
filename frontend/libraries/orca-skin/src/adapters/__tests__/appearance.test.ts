import { describe, expect, it } from 'vitest';

import { homePalettes } from '../appearance';

describe('home palettes', () => {
  it('given the light and dark palettes, when compared, then both define the same color names and differ in the base', () => {
    expect(Object.keys(homePalettes.light).sort()).toEqual(Object.keys(homePalettes.dark).sort());
    expect(homePalettes.light.bgBase).not.toBe(homePalettes.dark.bgBase);
  });
});
