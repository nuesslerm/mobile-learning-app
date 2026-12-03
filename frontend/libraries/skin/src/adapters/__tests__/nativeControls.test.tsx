import { beforeEach, describe, expect, it, vi } from 'vitest';

import { KeyboardAvoidingSurface, nativePullToRefresh } from '../nativeControls';

const mock = vi.hoisted(() => ({
  platform: { OS: 'ios' },
  nativeKeyboardSurface: () => null,
  nativeRefresh: () => null,
  view: () => null,
}));

// eslint-disable-next-line no-restricted-properties -- The platform adapter selects the platform component.
vi.mock('react-native', () => ({
  Platform: mock.platform,
  KeyboardAvoidingView: mock.nativeKeyboardSurface,
  RefreshControl: mock.nativeRefresh,
  View: mock.view,
}));

describe('Given native controls shared by both skins', () => {
  beforeEach(() => {
    mock.platform.OS = 'ios';
  });

  it('when shown on a phone, then native keyboard avoidance and pull-to-refresh remain available', () => {
    const onRefresh = vi.fn();
    expect(KeyboardAvoidingSurface({ enabled: true, behavior: 'padding' })).toMatchObject({
      type: mock.nativeKeyboardSurface,
      props: { enabled: true, behavior: 'padding' },
    });
    expect(nativePullToRefresh(onRefresh)).toMatchObject({
      type: mock.nativeRefresh,
      props: { onRefresh, refreshing: false },
    });
  });

  it('when drawn in a browser, then the surface renders without native-only controls', () => {
    mock.platform.OS = 'web';
    expect(KeyboardAvoidingSurface({ testID: 'sheet', enabled: true })).toMatchObject({
      type: mock.view,
      props: { testID: 'sheet' },
    });
    expect(nativePullToRefresh(vi.fn())).toBeUndefined();
  });
});
