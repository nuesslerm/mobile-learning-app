import type { HomeEmptyStateProps, HomeTabDescriptor, HomeTabHeaderProps } from '../../../ports/Skin';
import { useSkin } from '../../SkinContext';
import { pageItem, stateItem } from '../stateItem';
import { fill, states } from './basicStates';
import { OVERLAY, useOpened } from './overlayStates';
import { ScreenSpecimen } from './screenSpecimen';

const noop = () => undefined;

type Header = Pick<HomeTabHeaderProps, 'onMenu' | 'actions'>;

const ACTIONS: HomeTabHeaderProps['actions'] = [
  { id: 'search', accessibilityLabel: 'Search', icon: 'search', onPress: noop },
  { id: 'options', accessibilityLabel: 'Options', icon: 'options', onPress: noop, active: true },
];

function Header(props: Header) {
  const skin = useSkin();
  return <skin.HomeTabHeader title="Agents" {...props} />;
}

export const HomeTabHeaderItem = stateItem(
  { id: 'home-tab-header', group: 'home', title: 'HomeTabHeader' },
  fill(states<Header>(Header, [{ id: 'title' }, { id: 'with-actions', actions: ACTIONS }, { id: 'with-menu-and-actions', onMenu: noop, actions: ACTIONS }])),
);

const TABS: readonly HomeTabDescriptor[] = [
  { id: 'feed', label: 'Feed' },
  { id: 'bots', label: 'Bots' },
  { id: 'agents', label: 'Agents' },
  { id: 'usage', label: 'Usage' },
  { id: 'automations', label: 'Automations' },
];

function TabBar({ badge, active = 'feed' }: { badge?: number; active?: HomeTabDescriptor['id'] }) {
  const skin = useSkin();
  return <skin.HomeTabBar tabs={TABS.map((tab) => (tab.id === 'agents' ? { ...tab, badge } : tab))} active={active} bottomInset={34} onSelect={noop} />;
}

export const HomeTabBarItem = stateItem(
  { id: 'home-tab-bar', group: 'home', title: 'HomeTabBar' },
  fill(states<{ badge?: number }>(TabBar, [{ id: 'default' }, { id: 'with-badge', badge: 2 }])),
);

type Empty = Pick<HomeEmptyStateProps, 'message'>;

function Empty(props: Empty) {
  const skin = useSkin();
  return <skin.HomeEmptyState icon="automations" title="No automations yet" {...props} />;
}

export const HomeEmptyStateItem = stateItem(
  { id: 'home-empty-state', group: 'home', title: 'HomeEmptyState' },
  fill(states<Empty>(Empty, [{ id: 'title' }, { id: 'with-message', message: 'Automations you create on the desktop appear here.' }])),
);

function Agents() {
  const skin = useSkin();
  return (
    <skin.HomeAgentSection
      title="Today"
      rows={[
        { id: 'resume', title: 'Fix the flaky resume test', place: 'mobile-app · main', age: '2m', unread: true, status: 'working' },
        { id: 'approval', title: 'Wants to run pnpm test', place: 'mobile-app · feed', age: '8m', unread: false, status: 'waiting' },
        { id: 'login', title: 'Needs a sign-in', place: 'backend · auth', age: '20m', unread: false, status: 'blocked' },
        { id: 'timeouts', title: 'Raise the API timeouts', place: 'backend · api', age: '40m', unread: false, status: 'done' },
        { id: 'types', title: 'Typecheck failed', place: 'backend · api', age: '1h', unread: false, status: 'failed' },
        { id: 'docs', title: 'Write the runbook', place: 'docs · main', age: '3h', unread: false, status: 'interrupted' },
      ]}
      onSelect={noop}
    />
  );
}

export const HomeAgentSectionItem = stateItem({ id: 'home-agent-section', group: 'home', title: 'HomeAgentSection' }, [{ id: 'every-status', Component: Agents, width: 'fill' }]);

function Search({ value }: { value: string }) {
  const skin = useSkin();
  return <skin.HomeSearchField value={value} onChangeText={noop} placeholder="Search agents" onClear={noop} />;
}

export const HomeSearchFieldItem = stateItem(
  { id: 'home-search-field', group: 'home', title: 'HomeSearchField' },
  fill(states<{ value: string }>(Search, [{ id: 'empty', value: '' }, { id: 'filled', value: 'resume' }])),
);

function HomeSurfaceAgents() {
  const skin = useSkin();
  return (
    <ScreenSpecimen>
      <skin.HomeSurface>
        <skin.HomeTabHeader title="Agents" onMenu={noop} actions={ACTIONS} />
        <skin.Stack grow>
          <Agents />
        </skin.Stack>
        <TabBar badge={2} active="agents" />
      </skin.HomeSurface>
    </ScreenSpecimen>
  );
}

export const HomeSurfaceItem = pageItem({ id: 'home-surface', group: 'home', title: 'HomeSurface' }, [{ id: 'agents', Component: HomeSurfaceAgents }]);

function HomeActionSheetOpen() {
  const skin = useSkin();
  const [open, setOpen] = useOpened();
  return (
    <skin.HomeActionSheet
      visible={open}
      groups={[
        [
          { id: 'all', label: 'All agents', checked: true, onPress: noop },
          { id: 'unread', label: 'Unread only', onPress: noop },
        ],
        [{ id: 'archive', label: 'Archive finished', disabled: true, onPress: noop }],
      ]}
      onClose={() => setOpen(false)}
      testID={OVERLAY}
    />
  );
}

export const HomeActionSheetItem = pageItem({ id: 'home-action-sheet', group: 'home', title: 'HomeActionSheet' }, [{ id: 'open', Component: HomeActionSheetOpen }]);
