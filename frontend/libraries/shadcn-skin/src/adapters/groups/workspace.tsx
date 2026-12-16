import type { Skin } from '@lib/skin';

import { PairedDesktops } from '../screens/PairedDesktops';
import { HostWorkspaceList } from '../screens/HostWorkspaceList';
import { WorkspaceActions } from '../screens/WorkspaceActions';
import { WorkspaceOptions } from '../screens/WorkspaceOptions';
import { PairingScreen } from '../screens/PairingScreen';
import { PairingCodeSheet } from '../screens/PairingCodeSheet';

export const workspaceEntries: Partial<Skin> = { PairedDesktops, HostWorkspaceList, WorkspaceActions, WorkspaceOptions, PairingScreen, PairingCodeSheet };
