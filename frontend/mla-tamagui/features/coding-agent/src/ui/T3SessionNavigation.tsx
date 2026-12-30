import { useLifetime } from '@lib/effects';
import { useCodingAgentPorts } from '../state/ports';
import { useChatResourceTabs, useSessionContext } from '../state/sessionQueries';
import { workspaceTabRoute, chatRoute, type CheckoutRow } from '../domain/workspaceCatalog';
import { SessionHeader, SessionTabsSheet } from '@lib/skin/ui';
import { AvailabilityNotice } from './AvailabilityNotice';
import { Logger } from '@lib/logging';
import { useCallback, useRef, useState, type ComponentRef } from 'react';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import type { Pairing } from '../domain/mobile';
import type { T3Conversation, T3MobilePort } from '../domain/t3Mobile';
import { useAgentNav } from '../state/agentNav';

function ReaderDestination({ id, session, onError }: {
  id: string;
  session: T3Conversation;
  onError: (message: string) => void;
}) {
  useLifetime(() => {
    let active = true;
    void session.openTab(id).catch((cause) => {
      Logger.withError(cause).warn('coding_agent.reader_selection_failed');
      if (active) onError('Could not update the capture destination.');
    });
    return () => { active = false; };
  });
  return null;
}

export function T3SessionNavigation({
  session,
  api,
  pair,
  id,
  title,
  checkout,
  checkoutId,
  connected,
  onBack,
  onReconnect,
  currentCheckout,
  missing,
  focused,
}: {
  session?: T3Conversation;
  api: T3MobilePort;
  pair?: Pairing | null;
  id: string;
  checkout?: string;
  checkoutId?: string;
  title: string;
  connected: boolean;
  onBack: () => void;
  onReconnect: () => void;
  currentCheckout?: CheckoutRow;
  missing: boolean;
  focused: boolean;
}) {
  const nav = useAgentNav();
  const { top, bottom } = useSafeAreaInsets();
  const [actionError, setError] = useState('');
  const [open, setOpen] = useState(false);
  const { workspaceTabs } = useCodingAgentPorts();
  const contextQuery = useSessionContext(api, pair, id, connected);
  const context = contextQuery.data;
  const resourceCheckout = currentCheckout?.id;
  const resourceQuery = useChatResourceTabs(workspaceTabs, pair, resourceCheckout, connected && focused);
  const resources = resourceQuery.data ?? [];
  const error = actionError || (contextQuery.isError && !contextQuery.isFetching ? 'Could not load workspace tabs.' : '');
  const selection = useRef(0);
  const currentSession = useRef(session);
  currentSession.current = session;
  const invalidateSelection = useCallback((view: ComponentRef<typeof View> | null) => {
    if (!view) selection.current += 1;
  }, []);
  const dismiss = () => {
    selection.current += 1;
    setOpen(false);
  };
  function refresh() {
    setError('');
    if (!pair || !connected) return;
    void contextQuery.refetch();
    if (workspaceTabs && resourceCheckout && focused) void resourceQuery.refetch();
  }

  const tabs = context?.sessions ?? [];
  const isReader = tabs.some((tab) => tab.id === id && tab.reader);
  const sessions = tabs.some((tab) => tab.id === id)
    ? tabs
    : [...tabs, { id, title }];
  const workspace = currentCheckout?.name ?? checkout ?? context?.workspace ?? 'Terminal';
  async function selectTab(next: string) {
    const request = ++selection.current;
    const isCurrent = () => request === selection.current && session === currentSession.current;
    if (workspaceTabs && pair && resourceCheckout && resources.some(tab => tab.id === next)) {
      try {
        await workspaceTabs.layout(pair, resourceCheckout, { action: 'select', id: next });
        if (!isCurrent()) return;
        dismiss();
        nav.replace(workspaceTabRoute(resourceCheckout, workspace));
      } catch (cause) {
        Logger.withError(cause).warn('coding_agent.open_resource_tab_failed');
        if (isCurrent()) setError('Could not open the selected tab.');
      }
      return;
    }
    if (next !== id && tabs.find((tab) => tab.id === next)?.needsProjection) {
      if (!session) {
        setError('Reconnect to open this tab.');
        return;
      }
      try {
        await session.openTab(next);
      } catch (cause) {
        Logger.withError(cause).warn('coding_agent.t3.open_tab_failed');
        if (isCurrent()) setError('Could not open the selected tab.');
        return;
      }
    }
    if (!isCurrent()) return;
    dismiss();
    if (next !== id)
      nav.replace(chatRoute(next, checkout, checkoutId));
  }

  return (
    <View ref={invalidateSelection}>
      {focused && isReader && connected && session && (
        <ReaderDestination key={id} id={id} session={session} onError={setError} />
      )}
      <SessionHeader
        files={session}
        onOpenTextSettings={() => nav.push('/coding-agent/native-chat-settings')}
        workspace={workspace}
        title={sessions.find((s) => s.id === id)?.title ?? title}
        directory={currentCheckout?.directory}
        branch={currentCheckout?.branch}
        connected={connected}
        topInset={top}
        tabs={resources.length ? [...sessions,...resources] : undefined}
        activeId={id}
        onSelectTab={(next)=>void selectTab(next)}
        tabCount={sessions.length + resources.length}
        onBack={onBack}
        onReconnect={onReconnect}
        onOpenSourceControl={pair && !missing ? () => nav.push(`/coding-agent/source-control?thread=${encodeURIComponent(id)}${checkoutId ? '&checkoutId=' + encodeURIComponent(checkoutId) : ''}`) : undefined}
        onNewTab={currentCheckout && !missing ? () => nav.push(workspaceTabRoute(currentCheckout.id, workspace, true)) : undefined}
        onShowTabs={() => {
          setOpen(true);
          refresh();
        }}
      />
      {missing && connected && <AvailabilityNotice missing onAction={() => nav.replace('/coding-agent?host=1')} />}
      {open && (
        <SessionTabsSheet
          visible
          workspace={workspace}
          activeId={id}
          sessions={[...sessions, ...resources]}
          bottomInset={bottom}
          error={error || undefined}
          onRetry={refresh}
          onClose={dismiss}
          onSelect={(next) => { void selectTab(next); }}
        />
      )}
    </View>
  );
}
