import { useCodingAgentPorts } from '../state/ports';
import { AvailabilityNotice } from './AvailabilityNotice';
import { type HostWorkspaceListProps } from '@lib/skin';
import { HostWorkspaceList, WorkspaceActions } from '@lib/skin/ui';
import { Logger } from '@lib/logging';
import { useCallback, useRef, useState, type ComponentRef } from 'react';
import { View } from 'react-native';
import type { Pairing } from '../domain/mobile';
import { WorktreeMissing, RcaUnavailable, type T3MobilePort } from '../domain/t3Mobile';
import {
  chatRoute, workspaceTabRoute,
  resolveWorkspaceStatus,
  desktopPlatform,
  type CheckoutSessions,
  type WorkspaceCatalog,
  type CheckoutRow,
  type WorkspaceStatus,
  type CheckoutEdit,
} from '../domain/workspaceCatalog';
import { useWorkspacePreferences, useWorkspaceStatuses } from '../state/workspaceQueries';
import { T3WorkspaceOptions } from './T3WorkspaceOptions';

import { useWorkspaceDisclosure } from '../state/useWorkspaceDisclosure';
import { T3SourceControl } from './T3SourceControl';
import { useAgentNav } from '../state/agentNav';

export function T3HostWorkspaces({
  api,
  pair,
  catalog,
  offline,
  onReconnect,
  onUpdated,
  onCatalogUpdated,
  onBack,
}: {
  api: T3MobilePort;
  pair: Pairing;
  catalog: WorkspaceCatalog;
  offline: boolean;
  onReconnect: () => void;
  onUpdated: (row: CheckoutRow) => void;
  onCatalogUpdated: (next: WorkspaceCatalog) => void;
  onBack: () => void;
}) {
  const nav = useAgentNav();
  const { workspaceTabs } = useCodingAgentPorts();
  const { data: preferences, isPending: readingPreferences } = useWorkspacePreferences(api, pair);
  const disclosure = useWorkspaceDisclosure(api, pair);
  const [search, setSearch] = useState('');
  const [selected, setSelected] =
    useState<WorkspaceCatalog['checkouts'][number]>();
  const [actionRow, setActionRow] = useState<CheckoutRow>();
  const [sourceCheckout, setSourceCheckout] = useState<CheckoutRow>();
  const [mutationError, setMutationError] = useState('');
  const [statusPicker, setStatusPicker] = useState<{ choices?: WorkspaceStatus[]; selected?: string; failed: boolean }>();
  const statusRequest = useRef<AbortController | undefined>(undefined);
  const groupByStatus = preferences?.groupBy === 'workspace-status';
  const {
    statuses: statusGroups,
    failed: groupError,
    reload: reloadGroups,
    remember: rememberStatuses,
  } = useWorkspaceStatuses(api, pair, groupByStatus);
  const readingGroups = readingPreferences || (groupByStatus && !statusGroups && !groupError) || (!disclosure.ready && !disclosure.error);

  async function openStatuses() {
    if (!actionRow) return;
    statusRequest.current?.abort();
    const controller = new AbortController();
    statusRequest.current = controller;
    setStatusPicker({ failed: false });
    setMutationError('');
    try {
      const choices = await api.workspaceStatuses(pair, controller.signal);
      if (controller.signal.aborted) return;
      if (groupByStatus) rememberStatuses(choices);
      const selected = resolveWorkspaceStatus(choices, actionRow.workspaceStatus);
      setStatusPicker({ choices, selected: selected?.id, failed: false });
    } catch (cause) {
      if (controller.signal.aborted) return;
      Logger.withError(cause).warn('coding_agent.t3.workspace_statuses_failed');
      setStatusPicker({ failed: true });
    }
  }
  const [catalogError, setCatalogError] = useState<string>();
  const [saving, setSaving] = useState(false);
  const pending = useRef(false);
  const catalogRead = useRef<AbortController | undefined>(undefined);
  const [refreshing, setRefreshing] = useState(false);

  async function reloadCatalog() {
    setCatalogError(undefined);
    catalogRead.current?.abort();
    const controller = new AbortController();
    catalogRead.current = controller;
    setRefreshing(true);
    try {
      const result = await api.workspaces(pair, controller.signal);
      if (!controller.signal.aborted) onCatalogUpdated(result);
    } catch (cause) {
      if (!controller.signal.aborted) {
        Logger.withError(cause).warn('coding_agent.t3.checkout_refresh_failed');
        setCatalogError('Could not refresh workspaces.');
      }
    } finally {
      if (catalogRead.current === controller) setRefreshing(false);
    }
  }

  async function returnFromSource(changed: boolean) {
    setSourceCheckout(undefined);
    if (changed) await reloadCatalog();
  }
  async function edit(patch: CheckoutEdit) {
    if (!actionRow || pending.current) return;
    catalogRead.current?.abort();
    pending.current = true;
    setSaving(true);
    setMutationError('');
    try {
      const saved = await api.editWorkspace(pair, actionRow.id, patch);
      onUpdated(saved);
      setActionRow(undefined);
    } catch {
      Logger.warn('coding_agent.t3.workspace_edit_failed');
      setMutationError('Could not save the change. Try again.');
    } finally {
      pending.current = false;
      setSaving(false);
    }
  }
  const [sessions, setSessions] = useState<CheckoutSessions>();
  const [error, setError] = useState('');
  const [availability, setAvailability] = useState<'missing' | 'offline'>();
  const request = useRef<AbortController | undefined>(undefined);
  const bindHost = useCallback((view: ComponentRef<typeof View> | null) => {
    if (view) return;
    statusRequest.current?.abort();
    catalogRead.current?.abort();
    request.current?.abort();
  }, []);
  const open = async (id: string) => {
    const row = catalog.checkouts.find((r) => r.id === id);
    if (!row) return;
    request.current?.abort();
    const controller = new AbortController();
    request.current = controller;
    setSelected(row);
    setAvailability(undefined);
    setSessions(undefined);
    setError('');
    if (row.missing) {
      setAvailability('missing');
      return;
    }
    try {
      const found = await api.checkoutSessions(pair, id, controller.signal);
      if (controller.signal.aborted) return;
      if(workspaceTabs) {
        const resourceTabs = await workspaceTabs.layout(pair, id);
        if(controller.signal.aborted) return;
        if(resourceTabs.active || !found.sessions.length) {
          setSelected(undefined);
          nav.push(workspaceTabRoute(id,row.name));
          return;
        }
      }
      if (found.active) {
        setSelected(undefined);
        nav.push(chatRoute(found.active, row.name, row.id));
      } else setSessions(found);
    } catch (cause) {
      if (controller.signal.aborted) return;
      Logger.warn('coding_agent.t3.checkout_open_failed');
      setAvailability(cause instanceof WorktreeMissing ? 'missing' : cause instanceof RcaUnavailable ? 'offline' : undefined);
      setError(cause instanceof WorktreeMissing || cause instanceof RcaUnavailable ? cause.message : 'Could not load workspace chats.');
    }
  };
  if (sourceCheckout) return (
    <View ref={bindHost} style={hostStyle}>
      <T3SourceControl api={api} pair={pair} checkout={sourceCheckout} onBack={(changed) => void returnFromSource(changed)} />
    </View>
  );
  if (selected)
    return (
      <View ref={bindHost} style={hostStyle}>
        <HostWorkspaceList
          key={selected.id}
          title={selected.name}
          sections={[{ key: 'chats', rows: (sessions?.sessions ?? []).map((s) => ({
            id: s.id,
            name: s.title,
          })) }]}
          notice={
            availability ? undefined : error ||
            (!sessions
              ? 'Opening workspace…'
              : sessions.sessions.length
                ? undefined
                : 'No chats in this workspace.')
          }
          availability={availability && <AvailabilityNotice missing={availability === 'missing'} onAction={() => {
            if (availability === 'offline') void open(selected.id);
            else { setSelected(undefined); void returnFromSource(true); }
          }} />}
          retry={!availability && error ? () => void open(selected.id) : undefined}
          onBack={() => {
            request.current?.abort();
            setSelected(undefined);
            if (availability === 'missing') void returnFromSource(true);
          }}
          onSelect={(id) => nav.push(chatRoute(id, selected.name, selected.id))}
        />
      </View>
    );
  const filters = preferences?.filters;
  const query = search.trim().toLowerCase();
  const rows = catalog.checkouts.filter(
    (r) =>
      (!filters?.filterRepoIds.length ||
        filters.filterRepoIds.includes(catalog.repo)) &&
      !(filters?.hideDefaultBranchWorkspace && r.main) &&
      !(filters?.hideDetachedHeadWorkspaces && !r.branch) &&
      (r.name.toLowerCase().includes(query) ||
        r.branch?.toLowerCase().includes(query))
  );
  if (preferences?.sortBy === 'name')
    rows.sort((a, b) => a.name.localeCompare(b.name));
  else if (preferences?.sortBy !== 'manual')
    rows.sort(
      (a, b) => Number(b.main) - Number(a.main) || a.name.localeCompare(b.name)
    );
  type Section = HostWorkspaceListProps['sections'][number];
  const sections: Section[] = [];
  const pinned: Section = { key: 'pinned', label: 'Pinned', icon: 'pin', rows: [] };
  const byStatus = new Map<string, Section>();
  for (const status of statusGroups ?? []) {
    byStatus.set(status.id, { key: 'workspace-status:' + encodeURIComponent(status.id), label: status.label, rows: [] });
  }
  const projectGroup = preferences?.groupBy === 'repo';
  const other: Section = { key: projectGroup ? 'repo:' + catalog.repo : 'all', label: projectGroup ? catalog.repo : undefined,
    icon: projectGroup ? 'folder' : undefined, rows: [] };
  for (const row of rows) {
    const status = groupByStatus && statusGroups && resolveWorkspaceStatus(statusGroups, row.workspaceStatus);
    const section = row.pinned ? pinned : (status && byStatus.get(status.id)) || other;
    const detailed = preferences?.cardLayout !== 'compact';
    section.rows.push({
      id: row.id, name: row.name, unread: row.unread,
      project: detailed && groupByStatus ? catalog.repo : undefined,
      projectInTitle: !detailed && groupByStatus,
      detail: row.missing ? 'Worktree unavailable' : detailed ? row.branch ?? undefined : undefined,
    });
  }
  if (pinned.rows.length) sections.push(pinned);
  for (const section of byStatus.values()) {
    if (section.rows.length) sections.push(section);
  }
  if (other.rows.length || projectGroup) sections.push(other);
  return (
    <View ref={bindHost} style={hostStyle}>
      <HostWorkspaceList
        title={catalog.host.name}
        platform={offline ? 'Offline' : desktopPlatform(catalog.host.os)}
        offline={offline}
        availability={offline && <AvailabilityNotice reconnecting onAction={onReconnect} />}
        sections={readingGroups ? [] : sections}
        disclosure={disclosure}
        retry={disclosure.error ? disclosure.reload : groupError ? () => { void reloadGroups(); } : undefined}
        onActions={(id) => {
          setMutationError('');
          statusRequest.current?.abort();
          setStatusPicker(undefined);
          setActionRow(catalog.checkouts.find((r) => r.id === id));
        }}
        onSelect={(id) => void open(id)}
        notice={
          catalogError ?? disclosure.error ?? (groupError ? 'Could not load status groups.' : undefined) ?? (readingGroups ? 'Loading workspaces…' : rows.length
            ? undefined
            : query
              ? 'No matching workspaces.'
              : 'No workspaces.')
        }
        emptyAction={!offline && !readingGroups && !groupError && !disclosure.error && !catalog.checkouts.length && !query
          ? {
              description: 'Open a project in Orca on your computer, then refresh this list.',
              label: refreshing ? 'Refreshing workspaces…' : 'Refresh workspaces',
              pending: refreshing,
              onPress: () => void reloadCatalog(),
            }
          : undefined}
        search={{ value: search, onChange: setSearch }}
        onBack={onBack}
        options={
          <T3WorkspaceOptions
            api={api}
            pair={pair}
            projects={[{ id: catalog.repo, title: catalog.repo }]}
          />
        }
      />
      {actionRow && (
        <WorkspaceActions
          key={actionRow.id}
          name={actionRow.name}
          branch={actionRow.branch}
          automaticName={actionRow.automaticName ?? actionRow.name}
          pinned={!!actionRow.pinned}
          unread={!!actionRow.unread}
          onSourceControl={() => {
            setSourceCheckout(actionRow);
            setActionRow(undefined);
          }}
          statusPicker={statusPicker}
          onOpenStatuses={() => void openStatuses()}
          onStatus={id => void edit({ workspaceStatus: id })}
          onToggleRead={() => void edit({ isUnread: !actionRow.unread })}
          saving={saving}
          error={mutationError}
          onClose={() => {
            if (pending.current) return;
            statusRequest.current?.abort();
            setActionRow(undefined);
          }}
          onPin={() => void edit({ isPinned: !actionRow.pinned })}
          onRename={(name) =>
            name === actionRow.name
              ? setActionRow(undefined)
              : void edit({ displayName: name })
          }
        />
      )}
    </View>
  );
}

const hostStyle = { flex: 1 };
