import { createContext, useContext, type ReactNode } from 'react';

import type { SiteAccess } from '../domain/signIn';

const SiteAccessContext = createContext<SiteAccess | null>(null);

export function SiteAccessProvider({ value, children }: { value: SiteAccess; children: ReactNode }) {
  return <SiteAccessContext.Provider value={value}>{children}</SiteAccessContext.Provider>;
}

export function useSiteAccess(): SiteAccess {
  const access = useContext(SiteAccessContext);
  if (!access) throw new Error('SiteAccessProvider missing');
  return access;
}
