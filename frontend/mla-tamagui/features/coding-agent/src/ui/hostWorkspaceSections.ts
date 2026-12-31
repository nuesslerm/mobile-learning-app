import type { HostWorkspaceListProps } from '@lib/skin';

import { resolveWorkspaceStatus, type CheckoutRow, type WorkspaceCatalog, type WorkspaceStatus } from '../domain/workspaceCatalog';
import type { WorkspacePreferences } from '../domain/workspacePreferences';

type Section = HostWorkspaceListProps['sections'][number];

const byName = (a: CheckoutRow, b: CheckoutRow) => a.name.localeCompare(b.name);
const mainFirst = (a: CheckoutRow, b: CheckoutRow) => Number(b.main) - Number(a.main) || byName(a, b);

function isShown(row: CheckoutRow, repo: string, filters: WorkspacePreferences['filters'] | undefined, query: string): boolean {
  if (filters?.filterRepoIds.length && !filters.filterRepoIds.includes(repo)) return false;
  if (filters?.hideDefaultBranchWorkspace && row.main) return false;
  if (filters?.hideDetachedHeadWorkspaces && !row.branch) return false;
  return [row.name, row.branch ?? ''].some((text) => text.toLowerCase().includes(query));
}

/** The workspaces the desktop's filters and the search leave, in the desktop's order. */
function shownWorkspaces(catalog: WorkspaceCatalog, preferences: WorkspacePreferences | undefined, query: string): CheckoutRow[] {
  const rows = catalog.checkouts.filter((row) => isShown(row, catalog.repo, preferences?.filters, query));
  if (preferences?.sortBy === 'manual') return rows;
  return rows.sort(preferences?.sortBy === 'name' ? byName : mainFirst);
}

function rowOf(row: CheckoutRow, repo: string, detailed: boolean, groupByStatus: boolean): Section['rows'][number] {
  const branch = detailed ? row.branch ?? undefined : undefined;
  return {
    id: row.id, name: row.name, unread: row.unread,
    project: detailed && groupByStatus ? repo : undefined,
    projectInTitle: !detailed && groupByStatus,
    detail: row.missing ? 'Worktree unavailable' : branch,
  };
}

/** The sections of the workspace list: the pinned ones, one for each status when they are grouped by it, and the rest. */
export function hostWorkspaceSections(catalog: WorkspaceCatalog, preferences: WorkspacePreferences | undefined, statuses: WorkspaceStatus[] | undefined, query: string): Section[] {
  const groupByStatus = preferences?.groupBy === 'workspace-status';
  const groupByProject = preferences?.groupBy === 'repo';
  const pinned: Section = { key: 'pinned', label: 'Pinned', icon: 'pin', rows: [] };
  const other: Section = groupByProject ? { key: 'repo:' + catalog.repo, label: catalog.repo, icon: 'folder', rows: [] } : { key: 'all', rows: [] };
  const byStatus = new Map((statuses ?? []).map((status): [string, Section] => [status.id, { key: 'workspace-status:' + encodeURIComponent(status.id), label: status.label, rows: [] }]));
  for (const row of shownWorkspaces(catalog, preferences, query)) {
    const status = groupByStatus && statuses ? resolveWorkspaceStatus(statuses, row.workspaceStatus) : undefined;
    const section = row.pinned ? pinned : byStatus.get(status?.id ?? '') ?? other;
    section.rows.push(rowOf(row, catalog.repo, preferences?.cardLayout !== 'compact', groupByStatus));
  }
  return [pinned, ...byStatus.values(), other].filter((section) => section.rows.length > 0 || (section === other && groupByProject));
}
