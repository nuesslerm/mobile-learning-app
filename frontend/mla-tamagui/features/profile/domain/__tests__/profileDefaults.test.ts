import { describe, expect, it } from 'vitest';

import { DEFAULT_PROFILE, formatProfileField } from '../profileDefaults';

describe('profileDefaults', () => {
  it('provides non-empty defaults and trims empty fields to fallback', () => {
    expect(DEFAULT_PROFILE.displayName).toBe('Ada Lovelace');
    expect(formatProfileField('Ada', 'Not set')).toBe('Ada');
    expect(formatProfileField('   ', 'Not set')).toBe('Not set');
  });
});
