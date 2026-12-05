import { describe, expect, it } from 'vitest';

import { formatBytes } from '../formatBytes';

describe('formatBytes', () => {
  it('formats byte quantities cleanly across units', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(50_510_000)).toBe('48.2 MB');
    expect(formatBytes(134_900_000)).toBe('128.7 MB');
  });
});
