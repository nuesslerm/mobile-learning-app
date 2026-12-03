import { useState } from 'react';
import { describe, expect, it } from 'vitest';

import { renderScreen } from '../render';
import { startLeakProbe } from '../leakProbe';

describe('the leak probe', () => {
  it('given a screen that starts an interval and a window listener and never stops them, when it unmounts, then the probe still counts both', () => {
    const Leaky = () => {
      useState(() => {
        setInterval(() => undefined, 1000);
        window.addEventListener('resize', () => undefined);
      });
      return null;
    };
    const leak = startLeakProbe();
    try {
      renderScreen(<Leaky />).unmount();

      const left = leak.outstanding();
      expect(left.intervals).toBe(1);
      expect(left.listeners).toBeGreaterThanOrEqual(1);
    } finally {
      leak.stop();
    }
  });
});
