import { appConfig } from '@lib/app-config';
import { overrideKey, useDependencyOverrides } from '@lib/app-di';
import { tracedPort } from '@lib/tracing';
import { QueryClientProvider } from '@tanstack/react-query';
import { useMemo, type ReactNode } from 'react';

import { createMicrosoftSignIn } from '../data/microsoftSignIn';
import type { SignIn, SiteAccess } from '../domain/signIn';
import { createDashboardsQueryClient } from '../state/queryClient';
import { SiteAccessProvider } from '../state/siteAccess';

export const SIGN_IN_OVERRIDES = overrideKey<{ signIn: SignIn }>('dashboardsSignIn');

function createAccess(override: SignIn | undefined): SiteAccess {
  if (override) return { kind: 'signIn', signIn: override };
  if (__DEV__) return { kind: 'open' };
  const { microsoftSignIn, siteUrl } = appConfig;
  if (!microsoftSignIn || !siteUrl) return { kind: 'notConfigured' };
  return { kind: 'signIn', signIn: tracedPort(createMicrosoftSignIn({ ...microsoftSignIn, redirectUri: siteUrl }), 'sign_in') };
}

export function SignInContainer({ children }: { children: ReactNode }) {
  const { signIn } = useDependencyOverrides(SIGN_IN_OVERRIDES);
  const { access, client } = useMemo(() => ({ access: createAccess(signIn), client: createDashboardsQueryClient() }), [signIn]);
  return <QueryClientProvider client={client}><SiteAccessProvider value={access}>{children}</SiteAccessProvider></QueryClientProvider>;
}
