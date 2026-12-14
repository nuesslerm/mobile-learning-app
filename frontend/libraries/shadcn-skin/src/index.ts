import { orcaSkin, OrcaRootProvider, OrcaThemeProvider } from '@lib/orca-skin';
import type { Skin } from '@lib/skin';

import { layoutEntries } from './adapters/groups/layout';
import { controlsEntries } from './adapters/groups/controls';
import { pickersEntries } from './adapters/groups/pickers';
import { surfacesEntries } from './adapters/groups/surfaces';
import { contentEntries } from './adapters/groups/content';
import { overlaysEntries } from './adapters/groups/overlays';
import { chromeEntries } from './adapters/groups/chrome';
import { menusEntries } from './adapters/groups/menus';
import { chartsEntries } from './adapters/groups/charts';
import { homeEntries } from './adapters/groups/home';
import { settingsEntries } from './adapters/groups/settings';
import { chatEntries } from './adapters/groups/chat';
import { composerEntries } from './adapters/groups/composer';
import { sessionEntries } from './adapters/groups/session';
import { workspaceEntries } from './adapters/groups/workspace';
import { sourceControlEntries } from './adapters/groups/sourceControl';

// Entries not yet written for this design system fall back to Orca's (issue #134).
export const shadcnSkin: Skin = {
  ...orcaSkin,
  ...layoutEntries,
  ...controlsEntries,
  ...pickersEntries,
  ...surfacesEntries,
  ...contentEntries,
  ...overlaysEntries,
  ...chromeEntries,
  ...menusEntries,
  ...chartsEntries,
  ...homeEntries,
  ...settingsEntries,
  ...chatEntries,
  ...composerEntries,
  ...sessionEntries,
  ...workspaceEntries,
  ...sourceControlEntries,
};

export const ShadcnThemeProvider = OrcaThemeProvider;
export const ShadcnRootProvider = OrcaRootProvider;
