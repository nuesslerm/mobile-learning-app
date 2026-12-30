/// <reference types="vite/client" />
import { ciReportEnvelopeSchema } from '@db/ci-store';
import { realCiReportDocument } from '@db/ci-store/testing';
import { createFlowApp, screen, waitFor } from '@lib/flow-test-harness';
import type { ComponentType } from 'react';
import { describe, expect, it } from 'vitest';

import { createFixtureCiGateway } from '../../data/ciGateway';
import { cacheCosts, runPage } from '../../testing/runPages';
import { DASHBOARDS_OVERRIDES } from '../DashboardsContainer';
import { SIGN_IN_OVERRIDES } from '../SignInContainer';

const site = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../dashboards-app/**/*.tsx'),
  routesRoot: '../../../../dashboards-app/',
  includeRootLayout: true,
});

const open = (route: string, signedIn: boolean) => site.render(route, {
  overrides: {
    [SIGN_IN_OVERRIDES.name]: { signIn: { signedIn: async () => signedIn, begin: async () => undefined } },
    [DASHBOARDS_OVERRIDES.name]: { ciGateway: createFixtureCiGateway(ciReportEnvelopeSchema.parse(realCiReportDocument), [runPage('9')], cacheCosts) },
  },
});

describe('the published dashboards site (fixture gateway, no network)', () => {
  it('given someone who is signed in, when the CI page opens, then the newest run shows', async () => {
    await open('/dashboards/ci', true);

    await waitFor(() => expect(screen.getByTestId('RunHeadline-Title').textContent).toBe('Commit of run 9'));
  });

  it('given nobody is signed in, when the address of a run is opened, then the sign-in shows and nothing of the run', async () => {
    await open('/dashboards/ci/run/9', false);

    expect(await screen.findByTestId('SignInGate-Begin')).toBeTruthy();
    expect(screen.queryByTestId('RunHeadline')).toBeNull();
  });
});
