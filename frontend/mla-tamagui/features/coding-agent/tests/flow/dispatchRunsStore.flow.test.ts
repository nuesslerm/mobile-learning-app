import { DependencyOverridesProvider } from '@lib/app-di';
import { FlowProviders, renderHook, waitFor } from '@lib/flow-test-harness';
import { createElement, type ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';

import { CodingAgentContainer } from '../../src/di/CodingAgentContainer';
import { DispatchRunsGatewayError, type DispatchRunsGateway } from '../../src/domain/ports';
import { useDispatchRun, useDispatchRuns } from '../../src/state/useDispatchRuns';
import { createFixtureDispatchRunsGateway, FIXTURE_DISPATCH_RUN_IDS } from '../../src/testing';
import { SkinHarness } from '../../src/testing/SkinHarness';

function wrapperFor(gateway: DispatchRunsGateway) {
  const overrides = { 'coding-agent': { dispatchRuns: { gateway } } };
  return function Wrapper({ children }: { children: ReactNode }) {
    return createElement(FlowProviders, {
      children: createElement(SkinHarness, {
        children: createElement(DependencyOverridesProvider, {
          overrides,
          children: createElement(CodingAgentContainer, { children }),
        }),
      }),
    });
  };
}

describe('dispatch run queries', () => {
  it('given the fixture gateway, when the list is observed, then the fixture runs appear and the list is ready', async () => {
    // Given
    const gateway = createFixtureDispatchRunsGateway();

    // When
    const { result } = renderHook(useDispatchRuns, { wrapper: wrapperFor(gateway) });

    // Then
    await waitFor(() => expect(result.current.status).toBe('ready'));
    expect(result.current.runs.length).toBeGreaterThan(0);
  });

  it('given a running fixture, when detail polls, then the next two lines appear', async () => {
    // Given
    const gateway = createFixtureDispatchRunsGateway();
    const { result } = renderHook(() => useDispatchRun(FIXTURE_DISPATCH_RUN_IDS.running), { wrapper: wrapperFor(gateway) });
    await waitFor(() => expect(result.current.status).toBe('ready'));
    const firstLength = result.current.detail?.lines.length ?? 0;
    expect(firstLength).toBeGreaterThan(0);

    // When / Then
    await waitFor(() => expect(result.current.detail?.lines.length).toBe(firstLength + 2), { timeout: 5000 });
  });

  it('given a list that loaded, when the next poll rejects, then the previous runs remain visible with the error', async () => {
    // Given
    const fixture = createFixtureDispatchRunsGateway();
    const previousRuns = await fixture.listRuns();
    const listRuns = vi.fn<DispatchRunsGateway['listRuns']>()
      .mockResolvedValueOnce(previousRuns)
      .mockRejectedValue(new DispatchRunsGatewayError('listRuns: schema_failed', 0));
    const { result } = renderHook(useDispatchRuns, { wrapper: wrapperFor({ ...fixture, listRuns }) });
    await waitFor(() => expect(result.current.status).toBe('ready'));

    // When / Then
    await waitFor(() => expect(result.current.status).toBe('error'), { timeout: 8000 });
    expect(result.current.runs).toEqual(previousRuns);
    expect(result.current.error).toBe('listRuns: schema_failed');
  });
});
