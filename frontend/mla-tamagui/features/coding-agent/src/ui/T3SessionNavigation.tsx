import { useLifetime } from '@lib/effects';
import { useCodingAgent } from '../state/useCases';
import { useChatResourceTabs, useSessionContext } from '../state/sessionQueries';
import { workspaceTabRoute, chatRoute, type CheckoutRow } from '../domain/workspaceCatalog';
import { SessionHeader, SessionTabsSheet } from '@lib/skin/ui';
import { AvailabilityNotice } from './AvailabilityNotice';
import { Logger } from '@lib/logging';
import { useCallback, useRef, useState, type ComponentRef } from 'react';
import { View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import type { Pairing } from '../domain/mobile';
import type { T3Conversation } from '../domain/t3Mobile';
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

const sourceControlRoute = (thread: string, checkoutId: string | undefined) =>
  `/coding-agent/source-control?thread=${encodeURIComponent(thread)}${checkoutId ? '&checkoutId=' + encodeURIComponent(checkoutId) : ''}` as const;

/** The chats and the other tabs of the workspace a chat runs in, this chat among them even before the desktop lists it. */
function useSessionTabs({ pair, id, title, connected, focused, checkoutId }: {
  pair?: Pairing | null;
  id: string;
  title: string;
  connected: boolean;
  focused: boolean;
  checkoutId?: string;
}) {
  const { hasWorkspaceTabs } = useCodingAgent();
  const context = useSessionContext(pair, id, connected);
  const resources = useChatResourceTabs(pair, checkoutId, connected && focused);
  const tabs = context.data?.sessions ?? [];
  const own = tabs.find((tab) => tab.id === id);
  const others = resources.data ?? [];
  return {
    tabs,
    resources: others,
    all: [...(own ? tabs : [...tabs, { id, title }]), ...others],
    title: own?.title ?? title,
    receivesCaptures: focused && connected && Boolean(own?.reader),
    workspace: context.data?.workspace,
    error: context.isError && !context.isFetching ? 'Could not load workspace tabs.' : '',
    refetch() {
      if (!pair || !connected) return;
      void context.refetch();
      if (hasWorkspaceTabs && checkoutId && focused) void resources.refetch();
    },
  };
}

export function T3SessionNavigation({
  session,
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
  const { run, hasWorkspaceTabs } = useCodingAgent();
  const resourceCheckout = currentCheckout?.id;
  const known = useSessionTabs({ pair, id, title, connected, focused, checkoutId: resourceCheckout });
  const { tabs, resources } = known;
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
    known.refetch();
  }
  const workspace = currentCheckout?.name ?? checkout ?? known.workspace ?? 'Terminal';
  async function selectTab(next: string) {
    const request = ++selection.current;
    const isCurrent = () => request === selection.current && session === currentSession.current;
    if (hasWorkspaceTabs && pair && resourceCheckout && resources.some(tab => tab.id === next)) {
      try {
        await run({ kind: 'ChangeTabs', pair, checkoutId: resourceCheckout, action: { action: 'select', id: next } });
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

  const canOpen = currentCheckout && !missing;
  return (
    // on the web every view stacks on its own: without an order the chat below is drawn over the sheet
    <View ref={invalidateSelection} style={{ zIndex: 1 }}>
      {known.receivesCaptures && session && (
        <ReaderDestination key={id} id={id} session={session} onError={setError} />
      )}
      <SessionHeader
        files={session}
        onOpenTextSettings={() => nav.push('/coding-agent/native-chat-settings')}
        workspace={workspace}
        title={known.title}
        directory={currentCheckout?.directory}
        branch={currentCheckout?.branch}
        connected={connected}
        topInset={top}
        tabs={resources.length ? known.all : undefined}
        activeId={id}
        onSelectTab={(next)=>void selectTab(next)}
        tabCount={known.all.length}
        onBack={onBack}
        onReconnect={onReconnect}
        onOpenSourceControl={pair && !missing ? () => nav.push(sourceControlRoute(id, checkoutId)) : undefined}
        onNewTab={canOpen ? () => nav.push(workspaceTabRoute(currentCheckout.id, workspace, true)) : undefined}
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
          sessions={known.all}
          bottomInset={bottom}
          error={actionError || known.error || undefined}
          onRetry={refresh}
          onClose={dismiss}
          onSelect={(next) => { void selectTab(next); }}
        />
      )}
    </View>
  );
}
