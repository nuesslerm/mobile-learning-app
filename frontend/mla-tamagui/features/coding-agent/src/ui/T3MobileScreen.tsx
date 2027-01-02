import { readerDiscussion } from '@lib/app-platform';
import { WorkspaceTabsScreen } from './workspaceTabs/WorkspaceTabsScreen';
import { AvailabilityNotice } from './AvailabilityNotice';
import { T3HostWorkspaces } from './T3HostWorkspaces';
import { desktopSummary } from '../domain/workspaceCatalog';
import { useState } from 'react';
import { ScrollView, View } from 'react-native';
import { useAgentNav, useAgentParams } from '../state/agentNav';
import { Text } from '@lib/skin/layout';
import { Button, ChatSurface, Chip, Composer, HostWorkspaceList, PairedDesktops } from '@lib/skin/ui';
import { quickReplies } from '../domain/quickReplies';
import { WorktreeMissing } from '../domain/t3Mobile';
import { useCodingAgent } from '../state/useCases';
import { ChatKeyboardArea } from './ChatKeyboardArea';
import { T3SessionNavigation } from './T3SessionNavigation';
import { T3ComposerOptions } from './T3ComposerOptions';
import { T3Transcript } from './T3Transcript';
import { ChatScroll } from './ChatScroll';
import { OrcaHome } from './OrcaHome';
import { UnpairedFeed } from './UnpairedFeed';
import { T3PairingScreen } from './T3PairingScreen';
import { useT3Mobile } from '../state/useT3Mobile';
import { useThreadCheckout } from '../state/sessionQueries';
import { useRouteFocus } from '../state/useRouteFocus';
import { usePageContextStore } from '../state/pageContextStore';
import { summarizePageElement } from '../domain/workspaceTabs/pageContext';

export function T3MobileScreen({ threadId }: { threadId?: string }) {
  return <Session key={threadId ?? 'home'} threadId={threadId} />;
}

type MobileState = ReturnType<typeof useT3Mobile>;

const REPLIES = { flexDirection: 'row', flexWrap: 'wrap', gap: 10, paddingHorizontal: 16, paddingBottom: 12 } as const;

/** The desktop this phone is paired with, before a chat of it is open. */
function PairedHome({ state, pair, onPairDesktop }: { state: MobileState; pair: NonNullable<MobileState['pair']>; onPairDesktop: () => void }) {
  const nav = useAgentNav();
  const { home, offline, error, retry } = state;
  const online = home && { name: home.host.name, summary: desktopSummary(home) };
  return (
    <ChatSurface>
      <OrcaHome
        computer={home?.host.name}
        pair={pair}
        feed={
          <ScrollView contentContainerStyle={{ paddingHorizontal: 16 }}>
            <PairedDesktops
              desktop={offline
                ? { name: home?.host.name ?? new URL(pair.endpoint).hostname, summary: 'Offline · Reconnecting…', offline: true }
                : online}
              onOpen={() => nav.push('/coding-agent?host=1')}
              onPair={onPairDesktop}
            />
            {offline ? <AvailabilityNotice reconnecting onAction={retry} /> : error ? (
              <View style={{ paddingVertical: 12, gap: 12 }}>
                <View role="alert">
                  <Text>{error}</Text>
                </View>
                <Button label="Try again" onPress={retry} />
              </View>
            ) : (
              !home && <Text>Loading workspaces…</Text>
            )}
          </ScrollView>
        }
      />
    </ChatSurface>
  );
}

function ThreadNotice({ state }: { state: MobileState }) {
  const nav = useAgentNav();
  if (state.offline) return <AvailabilityNotice reconnecting onAction={state.retry} />;
  if (state.worktreeMissing) return <AvailabilityNotice missing onAction={() => nav.replace('/coding-agent?host=1')} />;
  if (!state.error) return null;
  return (
    <View role="alert">
      <Text marginX="lg" marginTop="md">{state.error}</Text>
    </View>
  );
}

function ThreadChat({ state, checkoutMissing }: { state: MobileState; checkoutMissing: boolean }) {
  const { newId } = useCodingAgent();
  const discussion = readerDiscussion.usePending();
  const pageElement = usePageContextStore((store) => store.element);
  const { snapshot, imageSession } = state;
  const hasWorktree = !checkoutMissing && !state.worktreeMissing;
  const replies = snapshot && state.connected && hasWorktree && !state.busy ? quickReplies(snapshot) : [];
  return (
    <ChatKeyboardArea>
      <ChatScroll>
        {snapshot && <T3Transcript snapshot={snapshot} session={imageSession} newId={newId} />}
        {replies.length > 0 && (
          <View testID="T3QuickReplies" style={REPLIES}>
            {replies.map((reply, index) => (
              <Button key={reply} label={reply} emphasis={index === 0 ? 'primary' : 'outline'} testID={`T3QuickReply-${index}`} onPress={() => { void state.send(reply); }} />
            ))}
          </View>
        )}
      </ChatScroll>
      {discussion && (
        <Chip testID="ReaderContext" label="Reader answer  ✕" size="sm" onPress={() => readerDiscussion.set()} />
      )}
      {pageElement && (
        <Chip
          testID="ComposerPageContext"
          label={`${summarizePageElement(pageElement)}  ✕`}
          icon="hand"
          size="sm"
          onPress={usePageContextStore.getState().clear}
        />
      )}
      <Composer
        suggestions={imageSession}
        leadingControls={
          snapshot && imageSession && (
            <T3ComposerOptions
              thread={snapshot.thread}
              session={imageSession}
              newId={newId}
              visible={state.modelPickerOpen}
              effortPicker={state.effortPicker}
              onVisibleChange={state.setModelPickerOpen}
            />
          )
        }
        value={state.draft}
        onChangeText={state.changeDraft}
        notice={state.notice}
        onPickSuggestion={state.pickSuggestion}
        onSend={() => { if (hasWorktree) void state.send(); }}
        sendLabel="Send message"
        canSend={state.connected && hasWorktree && !!state.draft.trim()}
        sending={state.busy}
        placeholder="Ask anything, @ to mention files, / for commands"
      />
    </ChatKeyboardArea>
  );
}

function Thread({ threadId, state, onBack }: { threadId: string; state: MobileState; onBack: () => void }) {
  const { checkout, checkoutId } = useAgentParams();
  const focused = useRouteFocus();
  const resolvedCheckout = useThreadCheckout(state.pair, threadId, checkoutId, focused && state.connected);
  const checkoutMissing = resolvedCheckout.error instanceof WorktreeMissing && !resolvedCheckout.isFetching;
  const { snapshot } = state;
  return (
    <ChatSurface>
      <T3SessionNavigation
        key={threadId}
        session={state.imageSession}
        pair={state.pair}
        id={threadId}
        checkout={checkout}
        checkoutId={checkoutId}
        title={snapshot?.thread.id === threadId ? snapshot.thread.title : 'Thread'}
        connected={state.connected}
        onBack={onBack}
        onReconnect={state.retry}
        currentCheckout={resolvedCheckout.isError ? undefined : resolvedCheckout.data}
        missing={checkoutMissing}
        focused={focused}
      />
      <ThreadNotice state={state} />
      {state.pair === undefined ? <Text>Opening connection…</Text> : <ThreadChat state={state} checkoutMissing={checkoutMissing} />}
    </ChatSurface>
  );
}

/** The workspaces of the paired desktop, or what stands in for them until they are read. */
function HostWorkspaces({ state, onBack }: { state: MobileState; onBack: () => void }) {
  const { pair, catalog, offline, error, retry } = state;
  if (pair && catalog)
    return (
      <T3HostWorkspaces
        key={pair.endpoint}
        pair={pair}
        catalog={catalog}
        offline={offline}
        onReconnect={retry}
        onUpdated={state.updateCheckout}
        onCatalogUpdated={state.replaceCatalog}
        onBack={onBack}
      />
    );
  return (
    <HostWorkspaceList
      title="Workspaces"
      sections={[]}
      notice={offline ? undefined : error || 'Loading workspaces…'}
      availability={offline && <AvailabilityNotice reconnecting onAction={retry} />}
      retry={!offline && error ? retry : undefined}
      onBack={onBack}
    />
  );
}

function Session({ threadId }: { threadId?: string }) {
  const nav = useAgentNav();
  const { workspace: workspaceMode, newTab, host, checkout, checkoutId } = useAgentParams();
  const { hasWorkspaceTabs } = useCodingAgent();
  const hostOpen = host === '1' && !threadId;
  const state = useT3Mobile(hostOpen, threadId, checkoutId);
  const [pairing, setPairing] = useState(false);
  const goBack = () =>
    nav.canGoBack() ? nav.back() : nav.replace('/coding-agent');
  if (pairing)
    return (
      <T3PairingScreen
        onBack={() => setPairing(false)}
        onPair={async (endpoint, code, signal) => {
          await state.connect(endpoint, code, signal);
          if (!signal.aborted) setPairing(false);
        }}
      />
    );
  const { pair } = state;
  if (workspaceMode === '1' && checkoutId && hasWorkspaceTabs && pair)
    return <WorkspaceTabsScreen key={checkoutId} pair={pair} checkout={checkoutId} name={checkout ?? checkoutId} showNew={newTab==='1'} onBack={goBack}/>;
  if (hostOpen && pair !== null) return <HostWorkspaces state={state} onBack={goBack} />;
  if (pair === null || (!threadId && !pair)) {
    return (
      <ChatSurface>
        <OrcaHome
          computer={pair}
          feed={pair === null && <UnpairedFeed onPairDesktop={() => setPairing(true)} />}
        />
      </ChatSurface>
    );
  }
  if (threadId) return <Thread threadId={threadId} state={state} onBack={goBack} />;
  return pair && <PairedHome state={state} pair={pair} onPairDesktop={() => setPairing(true)} />;
}
