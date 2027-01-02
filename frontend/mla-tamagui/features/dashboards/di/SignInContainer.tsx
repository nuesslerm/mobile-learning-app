import { appConfig } from '@lib/app-config';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { tracedPort } from '@lib/tracing';
import { bindUseCases } from '@lib/use-case';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';

import { createMicrosoftSignIn } from '../data/microsoftSignIn';
import type { SignIn } from '../domain/signIn';
import { SiteAccessProvider, type SiteAccess } from '../state/siteAccess';
import { signInHandlers } from '../state/useCases/signIn';
import { createDashboardsQueryClient } from './queryClient';

export const SIGN_IN_OVERRIDES = overrideKey<{ signIn: SignIn }>('dashboardsSignIn');

const withSignIn = (signIn: SignIn): SiteAccess => ({ kind: 'signIn', run: bindUseCases(signInHandlers, { signIn }) });

function createAccess(override: SignIn | undefined): SiteAccess {
  if (override) return withSignIn(override);
  if (__DEV__) return { kind: 'open' };
  const { microsoftSignIn, siteUrl } = appConfig;
  if (!microsoftSignIn || !siteUrl) return { kind: 'notConfigured' };
  return withSignIn(tracedPort(createMicrosoftSignIn({ ...microsoftSignIn, redirectUri: siteUrl }), 'sign_in'));
}

export function SignInContainer({ children }: { children: ReactNode }) {
  const { signIn } = useDependencyOverrides(SIGN_IN_OVERRIDES);
  const { access, client } = useMemo(() => ({ access: createAccess(signIn), client: createDashboardsQueryClient() }), [signIn]);
  return <QueryClientProvider client={client}><SiteAccessProvider value={access}>{children}</SiteAccessProvider></QueryClientProvider>;
}
