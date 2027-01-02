// @vitest-environment jsdom
import { bindUseCases } from '@lib/use-case';
import { traceUseCases } from '@lib/use-case/testing';
import { renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { describe, expect, it } from 'vitest';

import type { DashboardsPorts } from '../../domain/ports';
import { dashboardsHandlers, DashboardsProvider, useDashboards, type DashboardsUseCases } from '../useCases';
import { signInHandlers } from '../useCases/signIn';

/** Answers every question of every gateway the same. */
const silent = new Proxy({}, { get: () => async () => ({ status: 'not-configured' }) }) as never;
const ports: DashboardsPorts = { reportingGateway: silent, perfGateway: silent, ciGateway: silent, flowGateway: silent };

describe('the use cases of the dashboards', () => {
  it('given bound use cases, when each is run, then each is in the trace under its own name', async () => {
    // Given the use cases of the dashboards and of the sign-in
    const trace = traceUseCases();
    const run = bindUseCases(dashboardsHandlers, ports);
    const enter = bindUseCases(signInHandlers, { signIn: { signedIn: async () => false, begin: async () => { throw new Error('no network'); } } });

    // When each is run, and the sign-in fails to begin
    run({ kind: 'LocateRunLogs', runId: '9' });
    await Promise.all([
      run({ kind: 'LoadPlans' }),
      run({ kind: 'LoadPlanDetail', slug: 'a' }),
      run({ kind: 'LoadCurrentMetrics' }),
      run({ kind: 'LoadInfraMetrics', window: '1h' }),
      run({ kind: 'LoadPerfReport' }),
      run({ kind: 'LoadCiReport' }),
      run({ kind: 'LoadRunIndex' }),
      run({ kind: 'LoadRunPage', runId: '9' }),
      run({ kind: 'LoadCacheCosts' }),
      run({ kind: 'LoadFlowCatalog' }),
      run({ kind: 'LoadFlowFixture', id: 1 }),
      enter({ kind: 'CheckSignIn' }),
      enter({ kind: 'BeginSignIn' }).catch(() => undefined),
    ]);

    // Then the trace names every handler once, and only the failed one as an error
    const answered = trace.answered();
    expect(Object.keys(answered)).toEqual([...Object.keys(dashboardsHandlers), ...Object.keys(signInHandlers)].sort());
    expect(Object.entries(answered).filter(([, outcomes]) => outcomes.join() !== 'ok')).toEqual([['BeginSignIn', ['error']]]);
  });

  it('given a provider, when a hook asks for the use cases, then it gets the ones provided', () => {
    // Given bound use cases
    const run: DashboardsUseCases = bindUseCases(dashboardsHandlers, ports);
    const wrapper = ({ children }: { children: ReactNode }) => <DashboardsProvider value={run}>{children}</DashboardsProvider>;

    // When a hook asks for them
    const { result } = renderHook(() => useDashboards(), { wrapper });

    // Then they are the ones provided
    expect(result.current).toBe(run);
  });

  it('given no provider, when a hook asks for the use cases, then it fails naming the missing provider', () => {
    expect(() => renderHook(() => useDashboards())).toThrow('DashboardsProvider missing');
  });
});
