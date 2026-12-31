import { useState, type ComponentProps, type ReactNode } from 'react';
import {
  Platform,
  ScrollView,
  View,
} from 'react-native';
import {
  SafeAreaView,
  useSafeAreaInsets,
} from 'react-native-safe-area-context';
import { useSkinTheme } from '@lib/skin';
import { Button, ChatSurface, NewTabSheet, SessionHeader, SessionTabsSheet } from '@lib/skin/ui';
import { Logger } from '@lib/logging';
import { chatRoute } from '../../domain/workspaceCatalog';
import type { Pairing } from '../../domain/mobile';
import {
  WorktreeMissing,
  RcaUnavailable,
  type T3MobilePort,
} from '../../domain/t3Mobile';
import type {
  WorkspaceTabsPort,
} from '../../domain/workspaceTabs/tabs';
import { useWorkspaceTabs } from '../../state/workspaceTabs/useWorkspaceTabs';
import { useWorkspaceAgents, useWorkspaceChats } from '../../state/workspaceTabs/workspaceTabQueries';
import { ChatKeyboardArea } from '../ChatKeyboardArea';
import { AvailabilityNotice } from '../AvailabilityNotice';
import { TerminalTab } from './TerminalTab';
import { BrowserTab } from './BrowserTab';
import { MarkdownNoteTab } from './MarkdownNoteTab';
import { TabText as Text } from './tabParts';
import { useAgentNav } from '../../state/agentNav';

type Props = {
  api: WorkspaceTabsPort;
  mobile: T3MobilePort;
  pair: Pairing;
  checkout: string;
  name: string;
  showNew: boolean;
  onBack: () => void;
};
type Tabs = ReturnType<typeof useWorkspaceTabs>;
type Layout = NonNullable<Tabs['layout']>;
type Sheet = 'new' | 'tabs' | undefined;

/** The sheet over the tabs. Coming back to the route with the new-tab sheet asked for opens it again. */
function useSheet(showNew: boolean) {
  const [sheet, setSheet] = useState<Sheet>(() => showNew ? 'new' : undefined);
  const [previousShowNew, setPreviousShowNew] = useState(showNew);
  if (showNew !== previousShowNew) {
    setPreviousShowNew(showNew);
    if (showNew) setSheet('new');
  }
  return [sheet, setSheet] as const;
}

/** Whether the shown tab fills the screen; another tab never starts out that way. */
function useFullscreen(active: Layout['tabs'][number] | undefined) {
  const [previousActive, setPreviousActive] = useState(active?.id);
  const [fullscreenTab, setFullscreenTab] = useState<string>();
  if (previousActive !== active?.id) {
    setPreviousActive(active?.id);
    setFullscreenTab(undefined);
  }
  const fullscreen = active?.kind === 'browser' && fullscreenTab === active.id;
  return { fullscreen, toggleFullscreen: () => setFullscreenTab(fullscreen ? undefined : active?.id) };
}

function TabsNotice({ error, message, color, onReload, onHome }: { error: Tabs['error']; message: string; color: string; onReload: () => void; onHome: () => void }) {
  if (error instanceof WorktreeMissing) return <AvailabilityNotice missing reconnecting={false} onAction={onHome} />;
  if (error instanceof RcaUnavailable) return <AvailabilityNotice missing={false} reconnecting onAction={onReload} />;
  if (!error && !message) return null;
  return (
    <Text accessibilityRole="alert" style={{ color, padding: 12 }}>
      {error?.message ?? message}
    </Text>
  );
}

function TabContent({ active, layout, api, pair, checkout, color, fullscreen, toggleFullscreen }: Pick<Props, 'api' | 'pair' | 'checkout'> & {
  active: Layout['tabs'][number];
  layout: Layout;
  color: string;
  fullscreen: boolean;
  toggleFullscreen: () => void;
}) {
  return (
    <ChatKeyboardArea
      alignToScreenBottom={active.kind === 'browser'}
      restingBottom={active.kind === 'markdown' ? 4 : undefined}
    >
      {active.kind === 'terminal' && (
        <TerminalTab
          key={active.id}
          api={api}
          pair={pair}
          layout={layout}
          tab={active}
        />
      )}
      {active.kind === 'browser' && (
        <BrowserTab
          api={api}
          pair={pair}
          layout={layout}
          tab={active}
          color={color}
          fullscreen={fullscreen}
          toggleFullscreen={toggleFullscreen}
        />
      )}
      {active.kind === 'markdown' && (
        <MarkdownNoteTab
          key={active.id}
          api={api}
          pair={pair}
          checkout={checkout}
          directory={layout.directory}
          path={active.resource}
          color={color}
        />
      )}
    </ChatKeyboardArea>
  );
}

function NoTabs({ disabled, onNewTab }: { disabled: boolean; onNewTab: () => void }) {
  return (
    <View
      style={{
        flex: 1,
        alignItems: 'center',
        justifyContent: 'center',
      }}
    >
      <Button
        label="New Tab"
        disabled={disabled}
        onPress={onNewTab}
      />
    </View>
  );
}

function TabSheets({ sheet, setSheet, name, agents, tabs, layout, active, newId, run, onAgent, onSelect }: Pick<Tabs, 'layout' | 'run'> & {
  sheet: Sheet;
  setSheet: (sheet: Sheet) => void;
  name: string;
  agents: ComponentProps<typeof NewTabSheet>['agents'];
  tabs: ComponentProps<typeof SessionTabsSheet>['sessions'];
  active: string;
  newId: () => string;
  onAgent: (id: string) => void;
  onSelect: (id: string) => void;
}) {
  const { bottom } = useSafeAreaInsets();
  return (
    <>
      {sheet === 'new' && layout && (
        <NewTabSheet
          workspace={name}
          agents={agents}
          bottomInset={bottom}
          onClose={() => setSheet(undefined)}
          onAgent={onAgent}
          onCreate={(kind, url) => {
            setSheet(undefined);
            void run({
              action: 'create',
              kind,
              url,
              id: newId().replace(/-/g, '').slice(0, 20),
            });
          }}
        />
      )}
      {sheet === 'tabs' && (
        <SessionTabsSheet
          visible
          workspace={name}
          sessions={tabs}
          activeId={active}
          bottomInset={bottom}
          onClose={() => setSheet(undefined)}
          onRetry={() => void run()}
          onSelect={onSelect}
          closeableIds={layout?.tabs.map((t) => t.id)}
          onCloseTab={(id) => void run({ action: 'close', id })}
        />
      )}
    </>
  );
}

const BROWSER_ZOOM = {
  maximumZoomScale: 3.5,
  minimumZoomScale: 1,
  pinchGestureEnabled: true,
  bounces: false,
  keyboardShouldPersistTaps: 'always',
  contentInsetAdjustmentBehavior: 'never',
  showsVerticalScrollIndicator: false,
  showsHorizontalScrollIndicator: false,
  contentContainerStyle: { flex: 1 },
} as const;

/** What holds the screen: iOS pinches a page through the scroll view around it. */
function SessionViewport({ kind, children }: { kind: Layout['tabs'][number]['kind'] | undefined; children: ReactNode }) {
  if (Platform.OS !== 'ios' || kind !== 'browser') return <View style={{ flex: 1 }}>{children}</View>;
  return <ScrollView style={{ flex: 1 }} {...BROWSER_ZOOM}>{children}</ScrollView>;
}

function TabArea({
  error,
  busy,
  foreground,
  onNewTab,
  active,
  ...content
}: Omit<ComponentProps<typeof TabContent>, 'active'> & {
  error: Error | null | undefined;
  busy: boolean;
  foreground: boolean;
  onNewTab: () => void;
  active: Layout['tabs'][number] | undefined;
}) {
  if (error instanceof WorktreeMissing) return null;
  if (active) return foreground ? <TabContent active={active} {...content} /> : null;
  return error ? null : <NoTabs disabled={busy} onNewTab={onNewTab} />;
}

export function WorkspaceTabsScreen({
  api,
  mobile,
  pair,
  checkout,
  name,
  showNew,
  onBack,
}: Props) {
  const nav = useAgentNav();
  const { layout, error, busy, run, foreground } = useWorkspaceTabs(
    api,
    pair,
    checkout
  );
  const [sheet, setSheet] = useSheet(showNew);
  const { agents, agentError: agentsError } = useWorkspaceAgents(api, pair, sheet === 'new');
  const chats = useWorkspaceChats(mobile, pair, checkout, sheet);
  const [startError, setAgentError] = useState('');
  const agentError = startError || agentsError;
  const { top } = useSafeAreaInsets();
  const color = useSkinTheme().tabs.headerInk;
  const active = layout?.tabs.find((tab) => tab.id === layout.active);
  const { fullscreen, toggleFullscreen } = useFullscreen(active);
  const tabs = [...chats, ...(layout?.tabs ?? [])];
  const select = async (id: string) => {
    setSheet(undefined);
    if (layout?.tabs.some((t) => t.id === id)) {
      await run({ action: 'select', id });
      return;
    }
    if (await run({ action: 'select', id: null }))
      nav.replace(chatRoute(id, name, checkout));
  };
  const startAgent = async (id: string) => {
    setSheet(undefined);
    const agent = agents.find((a) => a.id === id);
    if (!agent || !layout) return;
    try {
      const next = await api.startAgent(pair, layout, agent);
      await run({ action: 'select', id: null });
      nav.replace(chatRoute(next, name, checkout));
    } catch (cause) {
      Logger.withError(cause).withMetadata({ reason: cause instanceof Error ? cause.message : String(cause) }).warn('coding_agent.workspace_start_agent_failed');
      setAgentError('Could not start ' + agent.name + ' in this checkout.');
    }
  };
  return (
    <ChatSurface>
      <SafeAreaView
        edges={fullscreen ? ['top', 'left', 'right'] : ['left', 'right']}
        style={{ flex: 1 }}
      >
        <SessionViewport kind={active?.kind}>
          {!fullscreen && (
            <SessionHeader
              workspace={name}
              title={active?.title ?? name}
              connected={!!layout && !error}
              tabs={tabs}
              activeId={active?.id}
              onSelectTab={(id) => void select(id)}
              branch={tabs.length === 1 ? '1 tab' : tabs.length + ' tabs'}
              onOpenSourceControl={() =>
                nav.push(
                  `/coding-agent/source-control?checkoutId=${encodeURIComponent(checkout)}`
                )
              }
              tabCount={tabs.length}
              topInset={top}
              directory={layout?.directory}
              onBack={onBack}
              onReconnect={() => void run()}
              onShowTabs={() => setSheet('tabs')}
              onNewTab={() => setSheet('new')}
            />
          )}
          <TabsNotice error={error} message={agentError} color={color} onReload={() => void run()} onHome={() => nav.replace('/coding-agent?host=1')} />
          {layout && (
            <TabArea
              error={error}
              busy={busy}
              foreground={foreground}
              onNewTab={() => setSheet('new')}
              active={active}
              layout={layout}
              api={api}
              pair={pair}
              checkout={checkout}
              color={color}
              fullscreen={fullscreen}
              toggleFullscreen={toggleFullscreen}
            />
          )}
          <TabSheets
            sheet={sheet}
            setSheet={setSheet}
            name={name}
            agents={agents}
            tabs={tabs}
            layout={layout}
            active={active?.id ?? ''}
            newId={mobile.newId}
            run={run}
            onAgent={(id) => void startAgent(id)}
            onSelect={(id) => void select(id)}
          />
        </SessionViewport>
      </SafeAreaView>
    </ChatSurface>
  );
}
