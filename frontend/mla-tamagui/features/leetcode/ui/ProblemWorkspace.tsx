import { useSkinTheme } from '@lib/skin';
import { Tabs } from '@lib/skin/ui';
import React from 'react';
import { PanResponder, Platform, ScrollView, View } from 'react-native';

import { PlanTab, type PlanEditor } from '../plan';
import { useBlockViewSettingStore } from '../state/blockViewSettingStore';
import { useLeetCode } from '../state/useCases';
import { useLeetCodeFlag } from '../state/useLeetCodeFlag';
import { BlockView, type BlocksSource } from './blocks/BlockView';
import { CodeHistoryList } from './CodeHistorySheet';
import { ProblemDescription } from './library/ProblemDescription';
import { ProblemEditorScreen, type WorkspaceEditorHandle } from './ProblemEditorScreen';

const SWIPE_ACTIVATE_DX = 20;
const SWIPE_THRESHOLD_PX = 60;

// What the plan tab holds until the editor beside it has handed over its own: realising is held back, so these are never called.
// On the web a panel is announced as its tab's; natively it is a plain box.
const panel = Platform.OS === 'web' ? ({ role: 'tabpanel' } as const) : ({ accessible: false } as const);
const PADDED = { padding: 18 } as const;

const NO_EDITOR: PlanEditor = {
  language: 'python',
  basis: async () => null,
  applyEdit: async () => ({ ok: false, reason: 'not-ready', code: 'not-ready' }),
};

type WorkspaceTab = 'problem' | 'plan' | 'code' | 'blocks' | 'history';

const LABELS: Record<WorkspaceTab, string> = { problem: 'Problem', plan: 'Plan', code: 'Code', blocks: 'Blocks', history: 'History' };

const subscribeNever = () => () => undefined;

export function ProblemWorkspace({ id, seed, lang }: { id?: string; seed?: string; lang?: 'javascript' }) {
  const aiEdit = useLeetCodeFlag('aiEdit');
  const blockView = useBlockViewSettingStore((s) => s.blockView);
  // Off by default, the code stays wired: see domain/featureFlags.ts.
  return <TabbedWorkspace id={id} seed={seed} lang={lang} plan={aiEdit} blocks={blockView} />;
}

function TabbedWorkspace({ id, seed, lang, plan, blocks }: { id?: string; seed?: string; lang?: 'javascript'; plan: boolean; blocks: boolean }) {
  const { colors } = useSkinTheme();
  const { libraryContent } = useLeetCode();
  // The export holds one template page for every id: hydrate as that page, then look the problem up.
  const hydrated = React.useSyncExternalStore(subscribeNever, () => true, () => false);
  const problem = hydrated && id ? libraryContent.problem(id) : undefined;
  const [picked, setTab] = React.useState<WorkspaceTab>('code');
  const [api, setApi] = React.useState<WorkspaceEditorHandle | null>(null);
  const [blocksSource, setBlocksSource] = React.useState<BlocksSource | null>(null);
  const order = React.useMemo<WorkspaceTab[]>(() => ['problem', ...(plan ? (['plan'] as const) : []), 'code', ...(blocks ? (['blocks'] as const) : []), 'history'], [plan, blocks]);
  const tab = order.includes(picked) ? picked : 'code';
  const tabRef = React.useRef(tab);
  const orderRef = React.useRef(order);
  tabRef.current = tab;
  orderRef.current = order;
  const consoleOpenRef = React.useRef(false);
  const handleConsoleOpenChange = React.useCallback((open: boolean) => {
    consoleOpenRef.current = open;
  }, []);

  const editorApi = React.useRef<WorkspaceEditorHandle | null>(null);
  const bindWorkspaceEditor = React.useCallback((installed: WorkspaceEditorHandle | null) => {
    editorApi.current = installed;
    // Only the Plan tab reads it while rendering; re-rendering for a handle nobody draws makes the editor install another.
    if (plan) setApi(installed);
  }, [plan]);
  const selectTab = React.useCallback((next: WorkspaceTab) => {
    if (tabRef.current === 'code' && next !== 'code') editorApi.current?.leaveCodeTab();
    setTab(next);
  }, []);

  const panResponder = React.useMemo(
    () =>
      PanResponder.create({
        // the Blocks tab is all block drags: the grip's drag has the touch, and a tab is chosen by a tap there
        onMoveShouldSetPanResponder: (_event, gesture) =>
          !consoleOpenRef.current &&
          tabRef.current !== 'blocks' &&
          Math.abs(gesture.dx) > SWIPE_ACTIVATE_DX &&
          Math.abs(gesture.dx) > Math.abs(gesture.dy),
        onPanResponderRelease: (_event, gesture) => {
          const at = orderRef.current.indexOf(tabRef.current);
          const next = orderRef.current[gesture.dx > SWIPE_THRESHOLD_PX ? at - 1 : gesture.dx < -SWIPE_THRESHOLD_PX ? at + 1 : at];
          if (next) selectTab(next);
        },
      }),
    [selectTab]
  );

  const handleTabChange = React.useCallback(
    (next: string) => selectTab(next as WorkspaceTab),
    [selectTab]
  );

  const bar = (
    <Tabs
      tabs={order.map((value) => ({ value, label: LABELS[value] }))}
      value={tab}
      onValueChange={handleTabChange}
      testID="ProblemWorkspaceTabs"
      itemTestID="ProblemWorkspaceTab"
    />
  );
  const panels = (
    <>
      {tab === 'problem' ? (
        <View {...panel} style={{ flex: 1 }}>
          <ScrollView testID="ProblemWorkspaceDescription" contentContainerStyle={PADDED}>
            {problem ? <ProblemDescription problem={problem} /> : null}
          </ScrollView>
        </View>
      ) : null}
      {plan ? (
        <View {...panel} style={{ flex: 1, display: tab === 'plan' ? 'flex' : 'none' }}>
          {/* The editor is mounted beside this tab, so its API arrives on the first frame or two; until then only realising is held back. */}
          <PlanTab problemId={id ?? ''} {...(api ?? NO_EDITOR)} canRealize={api !== null} />
        </View>
      ) : null}
      {blocks && tab === 'blocks' ? (
        <View {...panel} style={{ flex: 1 }}>
          {blocksSource ? (
            <ScrollView testID="ProblemWorkspaceBlocks">
              <BlockView {...blocksSource} />
            </ScrollView>
          ) : null}
        </View>
      ) : null}
      {tab === 'history' ? (
        <View {...panel} style={{ flex: 1 }}>
          <ScrollView testID="ProblemWorkspaceHistory" contentContainerStyle={PADDED}>
            <CodeHistoryList problemId={id ?? ''} onRestore={(code, language) => {
              editorApi.current?.restore(code, language);
              selectTab('code');
            }} />
          </ScrollView>
        </View>
      ) : null}
    </>
  );

  return (
    // The Code tab's editor is a web view that keeps its own gestures, so a swipe away from it starts on the tab bar.
    <View style={{ flex: 1, backgroundColor: colors.bgBase }} {...panResponder.panHandlers}>
      <ProblemEditorScreen id={id} seed={seed} lang={lang} underlapNativeHeader workspaceRef={bindWorkspaceEditor}
        onConsoleOpenChange={handleConsoleOpenChange} onBlocksSource={blocks ? setBlocksSource : undefined} tabs={{ bar, panels, codeShown: tab === 'code' }} />
    </View>
  );
}
