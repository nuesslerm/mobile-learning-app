import { describe, expect, it } from 'vitest';

import { DEFAULT_DEVICE_PRESET, DEVICE_REGISTRY, getDeviceSpecById, resolveOrientedViewport } from '../deviceModel.js';

describe('the device model', () => {
  it('given a phone that supports landscape, when its viewport is rotated, then width and height swap', () => {
    const spec = getDeviceSpecById(DEFAULT_DEVICE_PRESET);

    const portrait = resolveOrientedViewport(spec, 'portrait');
    const landscape = resolveOrientedViewport(spec, 'landscape');

    expect(landscape).toEqual({ width: portrait.height, height: portrait.width });
  });

  it('given the registry, when a preset id is looked up, then every id resolves to its own spec', () => {
    for (const spec of DEVICE_REGISTRY) expect(getDeviceSpecById(spec.id).id).toBe(spec.id);
  });
});
