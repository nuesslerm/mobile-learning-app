/// <reference types="vite/client" />
import type { ComponentType, ReactNode } from 'react';

import { SkinRoot } from '@feature/shell';
import { createFlowApp, screen } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { FixtureLaunch } from '../../../../lib/fixture-build/FixtureLaunch';

const fixtureBuild = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  wrapper: ({ children }: { children: ReactNode }) => <SkinRoot><FixtureLaunch>{children}</FixtureLaunch></SkinRoot>,
});

const says = (marker: string) => screen.getByTestId(marker).getAttribute('aria-label');

describe('a fixture build, opened at an address', () => {
  it('given an address that names a scenario, when it is opened, then the screen is in the state the scenario provides, and the build says so', async () => {
    await fixtureBuild.render('/dashboards/flows', { search: { scenario: 'dashboards.unreachable' } });

    expect(await screen.findByText('The flow catalog report is unreachable: http_503.')).toBeTruthy();
    expect([says('fuzzer-fixture-route'), says('fuzzer-fixture-scenario')]).toEqual(['/dashboards/flows', 'dashboards.unreachable']);
  });

  it('given an address without a scenario, when it is opened, then the feature shows its ready data and never the network', async () => {
    await fixtureBuild.render('/dashboards/flows');

    expect(await screen.findByText('Recorded journeys')).toBeTruthy();
    expect(says('fuzzer-fixture-scenario')).toBe('ready');
  });

  it('given a scenario of one feature, when a screen of another is opened, then the other feature is ready', async () => {
    await fixtureBuild.render('/coding-agent', { search: { scenario: 'dashboards.unreachable' } });

    expect(await screen.findByText('Fixture Mac')).toBeTruthy();
  });

  it('given a scenario no feature has, when it is opened, then the launch fails with its name', async () => {
    await expect(fixtureBuild.render('/dashboards', { search: { scenario: 'dashboards.gone' } }))
      .rejects.toThrow('No feature has a scenario dashboards.gone');
  });
});
