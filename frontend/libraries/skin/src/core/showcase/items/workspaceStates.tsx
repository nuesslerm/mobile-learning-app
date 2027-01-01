import type { HostWorkspaceListProps, WorkspaceActionsProps } from '../../../ports/HostWorkspaceList';
import type { SourceCommit, SourceControlProps, SourceFile } from '../../../ports/SourceControl';
import type { WorkspaceOptionGroup, WorkspaceOptionsProps } from '../../../ports/WorkspaceOptions';
import type { WorkspaceTabControlProps } from '../../../ports/WorkspaceTabComponents';
import { useSkin } from '../../SkinContext';
import { useSkinTheme } from '../../SkinThemeContext';
import { pageItem, stateItem } from '../stateItem';
import { states } from './basicStates';
import { OVERLAY, useOpened } from './overlayStates';
import { ScreenSpecimen } from './screenSpecimen';

const noop = () => undefined;
const resolved = async () => undefined;

const SECTIONS: HostWorkspaceListProps['sections'] = [
  { key: 'pinned', label: 'Pinned', icon: 'pin', rows: [{ id: 'resume', name: 'fix/resume-test', detail: 'Working · 2m', project: 'mobile-app', unread: true }] },
  {
    key: 'mobile-app',
    label: 'mobile-app',
    icon: 'folder',
    rows: [
      { id: 'main', name: 'main', detail: 'Idle · 1h' },
      { id: 'pinned-rows', name: 'feed/pinned-rows', detail: 'Waiting for approval' },
    ],
  },
  { key: 'backend', label: 'backend', icon: 'folder', rows: [{ id: 'api', name: 'api/timeouts', detail: 'Done · 3h' }] },
];

const OPTION_GROUPS: WorkspaceOptionGroup[] = [
  {
    label: 'Group by',
    segments: true,
    rows: [
      { label: 'Project', selected: true, kind: 'radio', onPress: noop },
      { label: 'Status', kind: 'radio', onPress: noop },
    ],
  },
  {
    rows: [
      { label: 'Show archived', kind: 'switch', selected: false, onPress: noop },
      { label: 'Sort', value: 'Recent', kind: 'page', onPress: noop },
    ],
  },
];

const SORT_GROUPS: WorkspaceOptionGroup[] = [
  {
    rows: [
      { label: 'Recent', description: 'The last one worked in comes first', kind: 'radio', selected: true, onPress: noop },
      { label: 'Name', kind: 'radio', onPress: noop },
    ],
  },
];

function Options(props: Partial<WorkspaceOptionsProps>) {
  const skin = useSkin();
  return (
    <skin.WorkspaceOptions
      visible={false}
      groups={OPTION_GROUPS}
      pageGroups={SORT_GROUPS}
      loading={false}
      saving={false}
      resetEnabled
      onOpen={noop}
      onClose={noop}
      onBack={noop}
      onReset={noop}
      onRetry={noop}
      {...props}
    />
  );
}

function workspacesState(shown: Partial<HostWorkspaceListProps>) {
  return function HostWorkspaceListState() {
    const skin = useSkin();
    return (
      <ScreenSpecimen>
        <skin.HostWorkspaceList
          title="Studio Mac"
          platform="macOS"
          sections={SECTIONS}
          disclosure={{ keys: new Set(['backend']), ready: true, change: noop }}
          search={{ value: '', onChange: noop }}
          options={<Options />}
          onBack={noop}
          onActions={noop}
          onSelect={noop}
          {...shown}
        />
      </ScreenSpecimen>
    );
  };
}

export const HostWorkspaceListItem = pageItem({ id: 'host-workspace-list', group: 'workspaces', title: 'HostWorkspaceList' }, [
  { id: 'grouped', Component: workspacesState({}) },
  { id: 'offline', Component: workspacesState({ offline: true, notice: 'Studio Mac is offline.', retry: noop }) },
  {
    id: 'empty',
    Component: workspacesState({ sections: [], emptyAction: { description: 'Create a workspace to start an agent.', label: 'New workspace', pending: false, onPress: noop } }),
  },
]);

const FILES: SourceFile[] = [
  { path: 'src/feed/ThreadFeed.tsx', status: 'modified', additions: 18, deletions: 4, binary: false },
  { path: 'src/feed/assets/empty.png', status: 'added', binary: true },
  { path: 'README.md', status: 'deleted', additions: 0, deletions: 12, binary: false },
];

const HOUR = 3_600_000;
/** Written a fixed time before now, so the age beside a commit reads the same on every day. */
const ago = (hours: number) => Date.now() - hours * HOUR - 60_000;
const COMMITS: SourceCommit[] = [
  { sha: 'a1b2c3d4e5f60718', shortSha: 'a1b2c3d', subject: 'Keep the feed pinned to its last row', author: 'Ada', authoredAtMs: ago(2), parent: 'f0e1d2c3b4a59687' },
  { sha: 'f0e1d2c3b4a59687', shortSha: 'f0e1d2c', subject: 'Show the pending approval above the composer', author: 'Grace', authoredAtMs: ago(30), parent: null },
];

const PANEL: SourceControlProps['prPanel'] = { result: { branch: 'fix/resume-test', pullRequest: null }, refresh: noop, open: noop, parseReference: () => null, link: resolved };
const PULL_REQUEST: SourceControlProps['prPanel'] = {
  ...PANEL,
  result: {
    branch: 'fix/resume-test',
    pullRequest: {
      number: 42,
      title: 'Keep the feed pinned to its last row',
      state: 'open',
      draft: false,
      base: 'main',
      head: 'fix/resume-test',
      author: 'ada',
      url: 'https://example.com/pull/42',
      description: 'The feed waits for the stream to finish before it scrolls.',
      mergeable: 'mergeable',
      reviewDecision: 'approved',
      files: 3,
      additions: 18,
      deletions: 16,
      checks: { passing: 6, failing: 0, pending: 1 },
    },
  },
};

const REVIEW: SourceControlProps['review'] = {
  index: 0,
  files: FILES,
  branch: true,
  viewed: new Set(['README.md']),
  lines: [
    { kind: 'context', text: 'export async function retry(run) {', oldLineNumber: 4, newLineNumber: 4 },
    { kind: 'delete', text: '  return run();', oldLineNumber: 5 },
    { kind: 'add', text: '  const first = await run();', newLineNumber: 5 },
    { kind: 'add', text: '  return first ?? run();', newLineNumber: 6 },
    { kind: 'context', text: '}', oldLineNumber: 6, newLineNumber: 7 },
  ],
  loading: false,
  back: noop,
  select: noop,
  toggleViewed: noop,
  advance: noop,
};

function sourceControlState(shown: Partial<SourceControlProps>) {
  return function SourceControlState() {
    const skin = useSkin();
    return (
      <ScreenSpecimen>
        <skin.SourceControl
          tab="changes"
          selectTab={noop}
          prPanel={PANEL}
          page="changes"
          comparison={{ base: 'main', ahead: 2, files: FILES, limited: false }}
          openFile={noop}
          openBranches={noop}
          switchingBranch={false}
          openHistory={noop}
          openCommit={noop}
          branch="fix/resume-test"
          head="a1b2c3d"
          commits={COMMITS}
          loading={false}
          loadingMore={false}
          onBack={noop}
          onRefresh={noop}
          {...shown}
        />
      </ScreenSpecimen>
    );
  };
}

export const SourceControlItem = pageItem({ id: 'source-control', group: 'workspaces', title: 'SourceControl' }, [
  { id: 'changes', Component: sourceControlState({}) },
  { id: 'pull-request', Component: sourceControlState({ tab: 'pr', prPanel: PULL_REQUEST }) },
  { id: 'no-pull-request', Component: sourceControlState({ tab: 'pr' }) },
  { id: 'commits', Component: sourceControlState({ page: 'commits' }) },
  {
    id: 'commit',
    // The page prints the day itself, so this commit keeps one.
    Component: sourceControlState({ page: 'detail', selected: { ...COMMITS[0], authoredAtMs: Date.UTC(2026, 8, 1, 12) }, detail: { body: 'The feed waits for the stream to finish.', initial: false, limited: false, files: FILES.slice(0, 2) } }),
  },
  { id: 'file-review', Component: sourceControlState({ review: REVIEW }) },
]);

function workspaceActionsState(shown: Partial<WorkspaceActionsProps>) {
  return function WorkspaceActionsState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened();
    if (!open) return null;
    return (
      <skin.WorkspaceActions
        name="fix/resume-test"
        automaticName="resume-test"
        branch="fix/resume-test"
        pinned={false}
        unread={false}
        saving={false}
        onClose={() => setOpen(false)}
        onRename={noop}
        onPin={noop}
        onSourceControl={noop}
        onToggleRead={noop}
        onOpenStatuses={noop}
        onStatus={noop}
        testID={OVERLAY}
        {...shown}
      />
    );
  };
}

export const WorkspaceActionsItem = pageItem({ id: 'workspace-actions', group: 'workspaces', title: 'WorkspaceActions' }, [
  { id: 'open', Component: workspaceActionsState({}) },
  { id: 'pinned-and-unread', Component: workspaceActionsState({ pinned: true, unread: true }) },
  {
    id: 'statuses',
    Component: workspaceActionsState({
      statusPicker: {
        choices: [
          { id: 'working', label: 'Working' },
          { id: 'review', label: 'In review' },
          { id: 'done', label: 'Done' },
        ],
        selected: 'working',
        failed: false,
      },
    }),
  },
]);

function workspaceOptionsState(visible: boolean, page?: string) {
  return function WorkspaceOptionsState() {
    const [open, setOpen] = useOpened(visible);
    return (
      <ScreenSpecimen marked={!visible} padded>
        <Options visible={open} page={page} onOpen={() => setOpen(true)} onClose={() => setOpen(false)} testID={OVERLAY} />
      </ScreenSpecimen>
    );
  };
}

export const WorkspaceOptionsItem = pageItem({ id: 'workspace-options', group: 'workspaces', title: 'WorkspaceOptions' }, [
  { id: 'closed', Component: workspaceOptionsState(false) },
  { id: 'open', Component: workspaceOptionsState(true) },
  { id: 'page', Component: workspaceOptionsState(true, 'Sort') },
]);

function NewTabSheetOpen() {
  const skin = useSkin();
  const [open, setOpen] = useOpened();
  if (!open) return null;
  return (
    <skin.NewTabSheet
      workspace="mobile-app"
      bottomInset={34}
      agents={[
        { id: 'claude', name: 'Claude' },
        { id: 'codex', name: 'Codex' },
        { id: 'opencode', name: 'OpenCode' },
      ]}
      onClose={() => setOpen(false)}
      onAgent={noop}
      onCreate={noop}
      testID={OVERLAY}
    />
  );
}

export const NewTabSheetItem = pageItem({ id: 'new-tab-sheet', group: 'workspaces', title: 'NewTabSheet' }, [{ id: 'open', Component: NewTabSheetOpen }]);

function sessionTabsState(error?: string) {
  return function SessionTabsSheetState() {
    const skin = useSkin();
    const [open, setOpen] = useOpened();
    return (
      <skin.SessionTabsSheet
        visible={open}
        workspace="mobile-app"
        sessions={[
          { id: 'chat', title: 'Fix the flaky resume test' },
          { id: 'terminal', title: 'Terminal' },
        ]}
        activeId="chat"
        closeableIds={['terminal']}
        onCloseTab={noop}
        bottomInset={34}
        error={error}
        onClose={() => setOpen(false)}
        onRetry={noop}
        onSelect={noop}
        testID={OVERLAY}
      />
    );
  };
}

export const SessionTabsSheetItem = pageItem({ id: 'session-tabs-sheet', group: 'workspaces', title: 'SessionTabsSheet' }, [
  { id: 'open', Component: sessionTabsState() },
  { id: 'failed', Component: sessionTabsState('Could not load the tabs.') },
]);

type Control = Omit<WorkspaceTabControlProps, 'onPress'>;

function Control(props: Control) {
  const skin = useSkin();
  return <skin.WorkspaceTabControl {...props} onPress={noop} />;
}

export const WorkspaceTabControlItem = stateItem(
  { id: 'workspace-tab-control', group: 'workspaces', title: 'WorkspaceTabControl' },
  states<Control>(Control, [
    { id: 'default', label: 'Copy' },
    { id: 'selected', label: 'Copy path', selected: true },
    { id: 'terminal', label: 'Esc', terminal: true },
    { id: 'terminal-selected', label: 'Ctrl', terminal: true, selected: true },
    { id: 'terminal-disabled', label: 'Tab', terminal: true, disabled: true },
    { id: 'browser-tool', label: 'Back', display: '‹', browser: 'tool' },
    { id: 'browser-tool-disabled', label: 'Forward', display: '›', browser: 'tool', disabled: true },
    { id: 'browser-key', label: 'Enter', browser: 'key' },
  ]),
);

function TabText() {
  const skin = useSkin();
  const { tabs } = useSkinTheme();
  return <skin.WorkspaceTabText style={{ color: tabs.ink }}>localhost:3000</skin.WorkspaceTabText>;
}

export const WorkspaceTabTextItem = stateItem({ id: 'workspace-tab-text', group: 'workspaces', title: 'WorkspaceTabText' }, [{ id: 'default', Component: TabText }]);

function TabInput() {
  const skin = useSkin();
  const { tabs } = useSkinTheme();
  return <skin.WorkspaceTabInput value="ls -la" onChangeText={noop} accessibilityLabel="Command" style={{ color: tabs.ink }} />;
}

export const WorkspaceTabInputItem = stateItem({ id: 'workspace-tab-input', group: 'workspaces', title: 'WorkspaceTabInput' }, [{ id: 'default', Component: TabInput, width: 'fill' }]);

function TabIcon() {
  const skin = useSkin();
  const { tabs } = useSkinTheme();
  return <skin.WorkspaceTabIcon name="monitor" size={16} color={tabs.ink} />;
}

export const WorkspaceTabIconItem = stateItem({ id: 'workspace-tab-icon', group: 'workspaces', title: 'WorkspaceTabIcon' }, [{ id: 'default', Component: TabIcon }]);
