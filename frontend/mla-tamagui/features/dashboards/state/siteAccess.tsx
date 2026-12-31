import { createContext, useContext, type ReactNode } from 'react';

import type { SignInUseCases } from './useCases/signIn';

/** What stands in front of the site: a sign-in, nothing on a development server, or no way in when the build names no tenant. */
export type SiteAccess = { kind: 'signIn'; run: SignInUseCases } | { kind: 'open' } | { kind: 'notConfigured' };

const SiteAccessContext = createContext<SiteAccess | null>(null);

export function SiteAccessProvider({ value, children }: { value: SiteAccess; children: ReactNode }) {
  return <SiteAccessContext.Provider value={value}>{children}</SiteAccessContext.Provider>;
}

export function useSiteAccess(): SiteAccess {
  const access = useContext(SiteAccessContext);
  if (!access) throw new Error('SiteAccessProvider missing');
  return access;
}
