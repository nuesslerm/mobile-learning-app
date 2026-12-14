import { describe, expect, it } from 'vitest';

import { isBuoyEnabled } from '../buoyPolicy';

const preview = { os: 'ios', deviceLab: '', dev: false, appEnv: 'staging' };

describe('Buoy in a preview', () => {
  it('Given a staging preview on a phone, when the app starts, then Buoy is on', () => {
    expect(isBuoyEnabled(preview)).toBe(true);
  });

  it('Given a device-lab build, when the app starts, then Buoy is on, so a skin can be switched on any screen', () => {
    expect(isBuoyEnabled({ ...preview, appEnv: undefined, deviceLab: '1' })).toBe(true);
  });

  it('Given a production release on a phone, when the app starts, then Buoy stays out', () => {
    expect(isBuoyEnabled({ os: 'ios', deviceLab: undefined, dev: false, appEnv: 'production' })).toBe(false);
  });

  it('Given a lab build that opts out with EXPO_PUBLIC_BUOY=off, when the app starts, then Buoy stays out', () => {
    expect(isBuoyEnabled({ ...preview, appEnv: undefined, deviceLab: '1', optOut: 'off' })).toBe(false);
  });

  it('Given the web, when the app starts, then Buoy stays out', () => {
    expect(isBuoyEnabled({ ...preview, os: 'web' })).toBe(false);
  });
});
