import type { Handler, Message } from '@lib/use-case';

import type { Pairing } from '../../domain/mobile';
import type { CodingAgentPorts } from '../../domain/ports';
import type { CheckoutEdit, CheckoutRow, WorkspaceCatalog, WorkspaceStatus } from '../../domain/workspaceCatalog';
import type { WorkspacePatch, WorkspacePreferences } from '../../domain/workspacePreferences';

type Desktop = Pick<CodingAgentPorts, 't3Mobile'>;

export type ListWorkspaces = Message<'ListWorkspaces', Promise<WorkspaceCatalog>> & { pair: Pairing; signal: AbortSignal };
export const listWorkspacesHandler: Handler<ListWorkspaces, Desktop> = ({ pair, signal }, { t3Mobile }) => t3Mobile.workspaces(pair, signal);

export type EditWorkspace = Message<'EditWorkspace', Promise<CheckoutRow>> & { pair: Pairing; checkoutId: string; edit: CheckoutEdit };
export const editWorkspaceHandler: Handler<EditWorkspace, Desktop> = ({ pair, checkoutId, edit }, { t3Mobile }) => t3Mobile.editWorkspace(pair, checkoutId, edit);

/** The statuses a workspace can have. */
export type ListWorkspaceStatuses = Message<'ListWorkspaceStatuses', Promise<WorkspaceStatus[]>> & { pair: Pairing; signal: AbortSignal };
export const listWorkspaceStatusesHandler: Handler<ListWorkspaceStatuses, Desktop> = ({ pair, signal }, { t3Mobile }) => t3Mobile.workspaceStatuses(pair, signal);

/** How the desktop groups, sorts and filters its workspaces. */
export type LoadWorkspacePreferences = Message<'LoadWorkspacePreferences', Promise<WorkspacePreferences>> & { pair: Pairing; signal: AbortSignal };
export const loadWorkspacePreferencesHandler: Handler<LoadWorkspacePreferences, Desktop> = ({ pair, signal }, { t3Mobile }) => t3Mobile.workspacePreferences(pair, signal);

export type SaveWorkspacePreferences = Message<'SaveWorkspacePreferences', Promise<WorkspacePreferences>> & { pair: Pairing; patch: WorkspacePatch };
export const saveWorkspacePreferencesHandler: Handler<SaveWorkspacePreferences, Desktop> = ({ pair, patch }, { t3Mobile }) => t3Mobile.saveWorkspacePreferences(pair, patch);

/** The keys of the workspace groups the person closed. */
export type LoadCollapsedGroups = Message<'LoadCollapsedGroups', Promise<string[]>> & { pair: Pairing; signal: AbortSignal };
export const loadCollapsedGroupsHandler: Handler<LoadCollapsedGroups, Desktop> = ({ pair, signal }, { t3Mobile }) => t3Mobile.workspaceDisclosure(pair, signal);

export type CollapseGroup = Message<'CollapseGroup', Promise<string[]>> & { pair: Pairing; key: string; collapsed: boolean };
export const collapseGroupHandler: Handler<CollapseGroup, Desktop> = ({ pair, key, collapsed }, { t3Mobile }) => t3Mobile.setWorkspaceDisclosure(pair, key, collapsed);
