import { describe, expect, it } from 'vitest';

import { isBuoyEnabled } from '../buoyPolicy';

const preview = { os: 'ios', deviceLab: '', dev: false, appEnv: 'staging' };

describe('Buoy in a preview', () => {
  it('Given a staging preview on a phone, when the app starts, then Buoy is on', () => {
    expect(isBuoyEnabled(preview)).toBe(true);
  });

  it('Given a device-lab build, when the app starts, then Buoy stays out so a test can read the screen', () => {
    expect(isBuoyEnabled({ ...preview, deviceLab: '1' })).toBe(false);
  });

  it('Given the web, when the app starts, then Buoy stays out', () => {
    expect(isBuoyEnabled({ ...preview, os: 'web' })).toBe(false);
  });
});
