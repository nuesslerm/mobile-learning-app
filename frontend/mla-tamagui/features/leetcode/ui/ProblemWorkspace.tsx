import { useSkinTheme } from '@lib/skin';
import { Tabs } from '@lib/skin/ui';
import React from 'react';
import { PanResponder, Platform, ScrollView, View } from 'react-native';

import { PlanTab, type PlanEditor } from '../plan';
import { useBlockViewSettingStore } from '../state/blockViewSettingStore';
import { useLeetCodeFlag } from '../state/useLeetCodeFlag';
import { BlockView, type BlocksSource } from './blocks/BlockView';
import { ProblemEditorScreen, type WorkspaceEditorHandle } from './ProblemEditorScreen';

const SWIPE_ACTIVATE_DX = 20;
const SWIPE_THRESHOLD_PX = 60;

// What the plan tab holds until the editor beside it has handed over its own: realising is held back, so these are never called.
// On the web a panel is announced as its tab's; natively it is a plain box.
const panel = Platform.OS === 'web' ? ({ role: 'tabpanel' } as const) : ({ accessible: false } as const);
const HIDDEN_KEPT = { position: 'absolute', width: '100%', height: '100%', opacity: 0, pointerEvents: 'none' } as const;

const NO_EDITOR: PlanEditor = {
  language: 'python',
  basis: async () => null,
  applyEdit: async () => ({ ok: false, reason: 'not-ready', code: 'not-ready' }),
};

type WorkspaceTab = 'plan' | 'code' | 'blocks';

export function ProblemWorkspace({ id, seed, lang }: { id?: string; seed?: string; lang?: 'javascript' }) {
  const { colors } = useSkinTheme();
  const aiEdit = useLeetCodeFlag('aiEdit');
  const blockView = useBlockViewSettingStore((s) => s.blockView);
  // Off by default, the code stays wired: see domain/featureFlags.ts. With neither tab on, the editor screen is the one view.
  return aiEdit || blockView ? (
    <TabbedWorkspace id={id} seed={seed} lang={lang} plan={aiEdit} blocks={blockView} />
  ) : (
    <View style={{ flex: 1, backgroundColor: colors.bgBase }}>
      <ProblemEditorScreen id={id} seed={seed} lang={lang} underlapNativeHeader />
    </View>
  );
}

function TabbedWorkspace({ id, seed, lang, plan, blocks }: { id?: string; seed?: string; lang?: 'javascript'; plan: boolean; blocks: boolean }) {
  const { colors } = useSkinTheme();
  const [picked, setTab] = React.useState<WorkspaceTab>('code');
  const [api, setApi] = React.useState<WorkspaceEditorHandle | null>(null);
  const [blocksSource, setBlocksSource] = React.useState<BlocksSource | null>(null);
  const order = React.useMemo<WorkspaceTab[]>(() => [...(plan ? (['plan'] as const) : []), 'code', ...(blocks ? (['blocks'] as const) : [])], [plan, blocks]);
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
    setApi(installed);
  }, []);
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

  return (
    <View style={{ flex: 1, backgroundColor: colors.bgBase }} {...panResponder.panHandlers}>
      {/* The responder sits on the tab shell, so a swipe is picked up over the
          tab bar and the Plan tab. The Code tab's editor is a web view that
          keeps its own gestures, so switching back is a tap on Code. */}
      <Tabs
        tabs={[...(plan ? [{ value: 'plan', label: 'Plan' }] : []), { value: 'code', label: 'Code' }, ...(blocks ? [{ value: 'blocks', label: 'Blocks' }] : [])]}
        value={tab}
        onValueChange={handleTabChange}
        testID="ProblemWorkspaceTabs"
        itemTestID="ProblemWorkspaceTab"
      />
      {/* The editor stays mounted behind the other tabs: on the web it is not displayed, natively it is kept laid out and unseen. */}
      <View
        {...panel}
        {...(Platform.OS !== 'web' && tab !== 'code' ? ({ accessibilityElementsHidden: true, importantForAccessibility: 'no-hide-descendants' } as const) : {})}
        style={[{ flex: 1, display: tab === 'code' || Platform.OS !== 'web' ? 'flex' : 'none' }, Platform.OS !== 'web' && tab !== 'code' ? HIDDEN_KEPT : null]}
      >
        <ProblemEditorScreen id={id} seed={seed} lang={lang} workspaceRef={bindWorkspaceEditor} onConsoleOpenChange={handleConsoleOpenChange} onBlocksSource={setBlocksSource} />
      </View>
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
    </View>
  );
}
