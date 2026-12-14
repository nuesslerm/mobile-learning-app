import { orcaSkin, OrcaRootProvider, OrcaThemeProvider } from '@lib/orca-skin';
import type { Skin } from '@lib/skin';

// Entries not yet written for this design system fall back to Orca's; each port in this object replaces one (issue #134).
export const shadcnSkin: Skin = {
  ...orcaSkin,
};

export const ShadcnThemeProvider = OrcaThemeProvider;
export const ShadcnRootProvider = OrcaRootProvider;
