import { describe, expect, it } from 'vitest';

import { computeDockBottomPadding, computeDockScrollPaddingBottom } from '../dockInset';

describe('dockInset', () => {
  it('Given an Android device with system bar insets, when computing dock bottom padding, then it stays cleanly above the inset', () => {
    expect(computeDockBottomPadding(24, 'android')).toBe(34);
    expect(computeDockBottomPadding(0, 'android')).toBe(14);
    expect(computeDockScrollPaddingBottom(24, 'android')).toBe(194);
  });

  it('Given iOS or web insets, when computing dock bottom padding, then iOS tucks below the home indicator and web uses the minimum margin', () => {
    expect(computeDockBottomPadding(34, 'ios')).toBe(20);
    expect(computeDockBottomPadding(0, 'web')).toBe(10);
    expect(computeDockScrollPaddingBottom(34, 'ios')).toBe(184);
  });
});
