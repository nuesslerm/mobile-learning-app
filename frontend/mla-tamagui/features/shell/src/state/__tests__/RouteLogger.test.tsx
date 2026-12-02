// @vitest-environment jsdom
import React from 'react';
import { render } from '@testing-library/react';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const pathname = vi.hoisted(() => ({ current: '/a' }));
const info = vi.hoisted(() => vi.fn());
vi.mock('expo-router', () => ({ usePathname: () => pathname.current }));
vi.mock('@lib/logging', () => ({ Logger: { info } }));

import { RouteLogger } from '../RouteLogger';

describe('route logger', () => {
  beforeEach(() => {
    info.mockClear();
    pathname.current = '/a';
  });

  it('given the first route, when mounted, then route.change is logged with no from', () => {
    render(<RouteLogger />);

    expect(info).toHaveBeenCalledWith('route.change', { to: '/a', from: undefined });
  });

  it('given a navigation, when the path changes, then the move names where it came from', () => {
    const view = render(<RouteLogger />);

    pathname.current = '/b';
    view.rerender(<RouteLogger />);

    expect(info).toHaveBeenLastCalledWith('route.change', { to: '/b', from: '/a' });
  });

  it('given a re-render on the same path, when nothing moved, then nothing more is logged', () => {
    const view = render(<RouteLogger />);

    view.rerender(<RouteLogger />);

    expect(info).toHaveBeenCalledTimes(1);
  });
});
