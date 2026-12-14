import type { Skin } from '@lib/skin';

import { SessionHeader } from '../screens/SessionHeader';
import { NewTabSheet } from '../screens/NewTabSheet';
import { SessionTabsSheet } from '../screens/SessionTabsSheet';
import { WorkspaceTabControl } from '../screens/WorkspaceTabControl';
import { WorkspaceTabText, WorkspaceTabInput, WorkspaceTabIcon } from '../screens/WorkspaceTabParts';

export const sessionEntries: Partial<Skin> = { SessionHeader, NewTabSheet, SessionTabsSheet, WorkspaceTabControl, WorkspaceTabText, WorkspaceTabInput, WorkspaceTabIcon };
