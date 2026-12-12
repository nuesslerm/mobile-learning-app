import { describe, expect, it } from 'vitest';

import { browserAddress } from './browserAddress';

describe('browserAddress', () => {
  it.each([
    ['example.com', 'https://example.com'],
    ['127.0.0.1:8081', 'http://127.0.0.1:8081'],
    ['localhost:19006/settings', 'http://localhost:19006/settings'],
    ['http://127.0.0.1:8081', 'http://127.0.0.1:8081'],
    ['localhost.evil.com', 'https://localhost.evil.com'],
  ])('Given %s typed in the address bar, when sent, then it navigates to %s', (typed, sent) => {
    expect(browserAddress(typed)).toBe(sent);
  });
});
