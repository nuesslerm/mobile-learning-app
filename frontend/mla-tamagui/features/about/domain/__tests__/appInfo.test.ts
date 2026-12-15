import { describe, expect, it } from 'vitest';

import { formatAppInfoValue, LICENCES_URL, NOT_AVAILABLE, REPOSITORY_URL } from '../appInfo';

describe('appInfo', () => {
  it('formats missing build values with a clear fallback', () => {
    expect(formatAppInfoValue(null)).toBe(NOT_AVAILABLE);
    expect(formatAppInfoValue('   ')).toBe(NOT_AVAILABLE);
    expect(formatAppInfoValue('1.0.0')).toBe('1.0.0');
    expect(LICENCES_URL).toBe(`${REPOSITORY_URL}/blob/main/LICENSE`);
  });

  it('given an undefined build value when it is formatted then the fallback is shown', () => {
    expect(formatAppInfoValue(undefined)).toBe(NOT_AVAILABLE);
  });

  it('given a whitespace-only build value when it is formatted then the fallback is shown', () => {
    expect(formatAppInfoValue('\t ')).toBe(NOT_AVAILABLE);
  });

  it('given a real build value when it is formatted then it is returned unchanged', () => {
    expect(formatAppInfoValue('build 42')).toBe('build 42');
  });

  it('given a null build value when it is formatted then the fallback names it as not available', () => {
    expect(formatAppInfoValue(null)).toBe(NOT_AVAILABLE);
    expect(NOT_AVAILABLE.length).toBeGreaterThan(0);
  });
});
