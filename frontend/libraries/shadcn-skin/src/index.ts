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

// Every entry is written by a group; the skins flow test fails when one is missing.
export const shadcnSkin = {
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
} as Skin;

export { ShadcnRootProvider, ShadcnThemeProvider, useShadcnSkinTheme } from './adapters/theme/providers';
