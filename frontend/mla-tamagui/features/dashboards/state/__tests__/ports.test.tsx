// @vitest-environment jsdom
import { renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { describe, expect, it } from 'vitest';

import type { DashboardsPorts } from '../../domain/ports';
import { DashboardsPortsProvider, useDashboardsPorts } from '../ports';

describe('dashboards ports', () => {
  it('given a provider, when a screen asks for the ports, then it gets the ones provided', () => {
    const ports = { reportingGateway: {} } as DashboardsPorts;
    const wrapper = ({ children }: { children: ReactNode }) => <DashboardsPortsProvider value={ports}>{children}</DashboardsPortsProvider>;

    const { result } = renderHook(() => useDashboardsPorts(), { wrapper });

    expect(result.current).toBe(ports);
  });

  it('given no provider, when a screen asks for the ports, then it fails naming the missing provider', () => {
    expect(() => renderHook(() => useDashboardsPorts())).toThrow('DashboardsPortsProvider missing');
  });
});
