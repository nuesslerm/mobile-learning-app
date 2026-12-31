import { AvailabilityNotice } from './AvailabilityNotice';
import { HostWorkspaceList, WorkspaceActions } from '@lib/skin/ui';
import { useOnUnmount } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';
import { View } from 'react-native';
import type { Pairing } from '../domain/mobile';
import type { T3MobilePort } from '../domain/t3Mobile';
import { chatRoute, desktopPlatform, type WorkspaceCatalog, type CheckoutRow } from '../domain/workspaceCatalog';
import { useWorkspacePreferences, useWorkspaceStatuses } from '../state/workspaceQueries';
import { T3WorkspaceOptions } from './T3WorkspaceOptions';

import { useCheckoutOpening } from '../state/useCheckoutOpening';
import { useWorkspaceDisclosure } from '../state/useWorkspaceDisclosure';
import { useWorkspaceEditing } from '../state/useWorkspaceEditing';
import { hostWorkspaceSections } from './hostWorkspaceSections';
import { T3SourceControl } from './T3SourceControl';
import { useAgentNav } from '../state/agentNav';

type Props = {
  api: T3MobilePort;
  pair: Pairing;
  catalog: WorkspaceCatalog;
  offline: boolean;
  onReconnect: () => void;
  onUpdated: (row: CheckoutRow) => void;
  onCatalogUpdated: (next: WorkspaceCatalog) => void;
  onBack: () => void;
};

/** Reading the desktop's workspaces again. */
function useCatalogRefresh({ api, pair, onCatalogUpdated }: Props) {
  const [error, setError] = useState<string>();
  const [refreshing, setRefreshing] = useState(false);
  const request = useRef<AbortController | undefined>(undefined);
  const stop = () => request.current?.abort();
  useOnUnmount(stop);
  async function reload() {
    setError(undefined);
    stop();
    const controller = new AbortController();
    request.current = controller;
    setRefreshing(true);
    try {
      const result = await api.workspaces(pair, controller.signal);
      if (!controller.signal.aborted) onCatalogUpdated(result);
    } catch (cause) {
      if (!controller.signal.aborted) {
        Logger.withError(cause).warn('coding_agent.t3.checkout_refresh_failed');
        setError('Could not refresh workspaces.');
      }
    } finally {
      if (request.current === controller) setRefreshing(false);
    }
  }
  return { error, refreshing, stop, reload: () => void reload() };
}

/** How the workspaces are grouped, read from the desktop: `ready` once nothing about it is still to come. */
function useGrouping(api: T3MobilePort, pair: Pairing) {
  const { data: preferences, isPending } = useWorkspacePreferences(api, pair);
  const disclosure = useWorkspaceDisclosure(api, pair);
  const byStatus = preferences?.groupBy === 'workspace-status';
  const { statuses, failed, reload, remember } = useWorkspaceStatuses(api, pair, byStatus);
  const waitsForStatuses = byStatus && !statuses && !failed;
  const waitsForDisclosure = !disclosure.ready && !disclosure.error;
  const retryStatuses = failed ? () => void reload() : undefined;
  return {
    preferences,
    disclosure,
    statuses,
    ready: !isPending && !waitsForStatuses && !waitsForDisclosure,
    error: disclosure.error ?? (failed ? 'Could not load status groups.' : undefined),
    retry: disclosure.error ? disclosure.reload : retryStatuses,
    remember: byStatus ? remember : () => undefined,
  };
}

/** A workspace that could not be left for its active chat: its chats, or why they are not there. */
function OpenedWorkspace({ row, opening, onGone }: { row: CheckoutRow; opening: ReturnType<typeof useCheckoutOpening>; onGone: () => void }) {
  const nav = useAgentNav();
  const { sessions, error, availability } = opening;
  const loaded = sessions?.length === 0 ? 'No chats in this workspace.' : undefined;
  const retry = () => opening.open(row);
  function leave() {
    opening.close();
    if (availability === 'missing') onGone();
  }
  return (
    <HostWorkspaceList
      key={row.id}
      title={row.name}
      sections={[{ key: 'chats', rows: (sessions ?? []).map((s) => ({ id: s.id, name: s.title })) }]}
      notice={availability ? undefined : error || (sessions ? loaded : 'Opening workspace…')}
      availability={availability && <AvailabilityNotice missing={availability === 'missing'} onAction={availability === 'offline' ? retry : leave} />}
      retry={!availability && error ? retry : undefined}
      onBack={leave}
      onSelect={(id) => nav.push(chatRoute(id, row.name, row.id))}
    />
  );
}

function RowActions({ row, editing, onSourceControl }: { row: CheckoutRow; editing: ReturnType<typeof useWorkspaceEditing>; onSourceControl: () => void }) {
  return (
    <WorkspaceActions
      key={row.id}
      name={row.name}
      branch={row.branch}
      automaticName={row.automaticName ?? row.name}
      pinned={!!row.pinned}
      unread={!!row.unread}
      onSourceControl={onSourceControl}
      statusPicker={editing.statusPicker}
      onOpenStatuses={editing.openStatuses}
      onStatus={id => editing.edit({ workspaceStatus: id })}
      onToggleRead={() => editing.edit({ isUnread: !row.unread })}
      saving={editing.saving}
      error={editing.error}
      onClose={editing.close}
      onPin={() => editing.edit({ isPinned: !row.pinned })}
      onRename={(name) => name === row.name ? editing.leave() : editing.edit({ displayName: name })}
    />
  );
}

export function T3HostWorkspaces(props: Props) {
  const { api, pair, catalog, offline } = props;
  const grouping = useGrouping(api, pair);
  const refresh = useCatalogRefresh(props);
  const opening = useCheckoutOpening(api, pair);
  const editing = useWorkspaceEditing(api, pair, { onSave: refresh.stop, onSaved: props.onUpdated, onStatuses: grouping.remember });
  const [search, setSearch] = useState('');
  const [sourceCheckout, setSourceCheckout] = useState<CheckoutRow>();
  const rowOf = (id: string) => catalog.checkouts.find((r) => r.id === id);
  if (sourceCheckout) return (
    <View style={hostStyle}>
      <T3SourceControl api={api} pair={pair} checkout={sourceCheckout} onBack={(changed) => {
        setSourceCheckout(undefined);
        if (changed) refresh.reload();
      }} />
    </View>
  );
  if (opening.selected)
    return (
      <View style={hostStyle}>
        <OpenedWorkspace row={opening.selected} opening={opening} onGone={refresh.reload} />
      </View>
    );
  const query = search.trim().toLowerCase();
  const sections = grouping.ready ? hostWorkspaceSections(catalog, grouping.preferences, grouping.statuses, query) : [];
  const isEmpty = !sections.some((section) => section.rows.length > 0);
  const settled = isEmpty ? (query ? 'No matching workspaces.' : 'No workspaces.') : undefined;
  const offersRefresh = !offline && grouping.ready && !grouping.error && !catalog.checkouts.length && !query;
  return (
    <View style={hostStyle}>
      <HostWorkspaceList
        title={catalog.host.name}
        platform={offline ? 'Offline' : desktopPlatform(catalog.host.os)}
        offline={offline}
        availability={offline && <AvailabilityNotice reconnecting onAction={props.onReconnect} />}
        sections={sections}
        disclosure={grouping.disclosure}
        retry={grouping.retry}
        onActions={(id) => editing.start(rowOf(id))}
        onSelect={(id) => {
          const row = rowOf(id);
          if (row) opening.open(row);
        }}
        notice={refresh.error ?? grouping.error ?? (grouping.ready ? settled : 'Loading workspaces…')}
        emptyAction={offersRefresh
          ? {
              description: 'Open a project in Orca on your computer, then refresh this list.',
              label: refresh.refreshing ? 'Refreshing workspaces…' : 'Refresh workspaces',
              pending: refresh.refreshing,
              onPress: refresh.reload,
            }
          : undefined}
        search={{ value: search, onChange: setSearch }}
        onBack={props.onBack}
        options={
          <T3WorkspaceOptions
            api={api}
            pair={pair}
            projects={[{ id: catalog.repo, title: catalog.repo }]}
          />
        }
      />
      {editing.row && (
        <RowActions row={editing.row} editing={editing} onSourceControl={() => {
          setSourceCheckout(editing.row);
          editing.leave();
        }} />
      )}
    </View>
  );
}

const hostStyle = { flex: 1 };
