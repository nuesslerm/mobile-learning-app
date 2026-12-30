import { readerDiscussion } from '@lib/app-platform';
import { WorkspaceTabsScreen } from './workspaceTabs/WorkspaceTabsScreen';
import { AvailabilityNotice } from './AvailabilityNotice';
import { T3HostWorkspaces } from './T3HostWorkspaces';
import { desktopSummary } from '../domain/workspaceCatalog';
import { useState } from 'react';
import { ScrollView, View } from 'react-native';
import { useAgentNav, useAgentParams } from '../state/agentNav';
import { Text } from '@lib/skin/layout';
import { Button, ChatSurface, Chip, Composer, HostWorkspaceList, PairedDesktops, ScreenHeader } from '@lib/skin/ui';
import { WorktreeMissing, type T3MobilePort } from '../domain/t3Mobile';
import { useCodingAgentPorts } from '../state/ports';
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
import { pageContext, usePageContextStore } from '../state/pageContextStore';
import { summarizePageElement } from '../domain/workspaceTabs/pageContext';

export function T3MobileScreen({ threadId }: { threadId?: string }) {
  const { t3Mobile } = useCodingAgentPorts();
  if (!t3Mobile) throw new Error('Missing T3 mobile adapter');
  return (
    <Session key={threadId ?? 'home'} api={t3Mobile} threadId={threadId} />
  );
}

function Session({ api, threadId }: { api: T3MobilePort; threadId?: string }) {
  const nav = useAgentNav();
  const { workspace: workspaceMode, newTab, host, checkout, checkoutId } = useAgentParams();
  const { workspaceTabs } = useCodingAgentPorts();
  const hostOpen = host === '1' && !threadId;
  const state = useT3Mobile(api, hostOpen, threadId, checkoutId);
  const discussion = readerDiscussion.usePending();
  const pageElement = usePageContextStore((state) => state.element);
  const focused = useRouteFocus();
  const resolvedCheckout = useThreadCheckout(api, state.pair, threadId, checkoutId, focused && state.connected);
  const checkoutMissing = resolvedCheckout.error instanceof WorktreeMissing && !resolvedCheckout.isFetching;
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
  if (workspaceMode === '1' && checkoutId && workspaceTabs && state.pair)
    return <WorkspaceTabsScreen key={checkoutId} api={workspaceTabs} mobile={api} pair={state.pair} checkout={checkoutId} name={checkout ?? checkoutId} showNew={newTab==='1'} onBack={goBack}/>;
  if (hostOpen && state.pair !== null && !state.catalog)
    return (
      <HostWorkspaceList
        title="Workspaces"
        sections={[]}
        notice={state.offline ? undefined : state.error || 'Loading workspaces…'}
        availability={state.offline && <AvailabilityNotice reconnecting onAction={state.retry} />}
        retry={!state.offline && state.error ? state.retry : undefined}
        onBack={goBack}
      />
    );
  if (state.pair === null || (!threadId && state.pair === undefined)) {
    return (
      <ChatSurface>
        <OrcaHome
          computer={state.pair}
          feed={state.pair === null && <UnpairedFeed onPairDesktop={() => setPairing(true)} />}
        />
      </ChatSurface>
    );
  }
  if (!threadId && state.pair) {
    if (host === '1' && state.catalog)
      return (
        <T3HostWorkspaces
          key={state.pair.endpoint}
          api={api}
          pair={state.pair}
          catalog={state.catalog}
          offline={state.offline}
          onReconnect={state.retry}
          onUpdated={state.updateCheckout}
          onCatalogUpdated={state.replaceCatalog}
          onBack={goBack}
        />
      );
    return (
      <ChatSurface>
        <OrcaHome
          computer={state.home?.host.name}
          api={api}
          pair={state.pair}
          feed={
            <ScrollView contentContainerStyle={{ paddingHorizontal: 16 }}>
              <PairedDesktops
                desktop={state.offline
                  ? { name: state.home?.host.name ?? new URL(state.pair.endpoint).hostname, summary: 'Offline · Reconnecting…', offline: true }
                  : state.home && { name: state.home.host.name, summary: desktopSummary(state.home) }}
                onOpen={() => nav.push('/coding-agent?host=1')}
                onPair={() => setPairing(true)}
              />
              {state.offline ? <AvailabilityNotice reconnecting onAction={state.retry} /> : state.error ? (
                <View>
                  <View role="alert">
                    <Text>{state.error}</Text>
                  </View>
                  <Button label="Try again" onPress={state.retry} />
                </View>
              ) : (
                !state.home && <Text>Loading workspaces…</Text>
              )}
            </ScrollView>
          }
        />
      </ChatSurface>
    );
  }
  return (
    <ChatSurface>
      {threadId ? (
        <T3SessionNavigation
          key={threadId}
          session={state.imageSession}
          api={api}
          pair={state.pair}
          id={threadId}
          checkout={checkout}
          checkoutId={checkoutId}
          title={
            state.snapshot?.thread.id === threadId
              ? state.snapshot.thread.title
              : 'Thread'
          }
          connected={state.connected}
          onBack={goBack}
          onReconnect={state.retry}
          currentCheckout={resolvedCheckout.isError ? undefined : resolvedCheckout.data}
          missing={checkoutMissing}
          focused={focused}
        />
      ) : (
        <ScreenHeader
          testID="MobileT3Header"
          title="Workspaces"
          onBack={goBack}
        />
      )}
      {state.offline ? <AvailabilityNotice reconnecting onAction={state.retry} /> :
        state.worktreeMissing ? <AvailabilityNotice missing onAction={() => nav.replace('/coding-agent?host=1')} /> :
        state.error ? (
          <View role="alert">
            <Text>{state.error}</Text>
          </View>
        ) : null}
      {state.pair === undefined ? (
        <Text>Opening connection…</Text>
      ) : (
        <ChatKeyboardArea>
          <ChatScroll>
            {state.snapshot && (
              <T3Transcript
                snapshot={state.snapshot}
                session={state.imageSession}
                newId={api.newId}
              />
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
              onPress={pageContext.clear}
            />
          )}
          <Composer
            suggestions={state.imageSession}
            leadingControls={
              state.snapshot &&
              state.imageSession && (
                <T3ComposerOptions
                  thread={state.snapshot.thread}
                  session={state.imageSession}
                  newId={api.newId}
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
            onSend={() => { if (!checkoutMissing && !state.worktreeMissing) void state.send(); }}
            sendLabel="Send message"
            canSend={state.connected && !checkoutMissing && !state.worktreeMissing && !!state.draft.trim()}
            sending={state.busy}
            placeholder="Ask anything, @ to mention files, / for commands"
          />
        </ChatKeyboardArea>
      )}
    </ChatSurface>
  );
}
