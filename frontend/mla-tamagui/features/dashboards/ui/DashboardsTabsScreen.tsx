import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useBreakpoint } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, Tabs } from '@lib/skin/ui';
import { useState } from 'react';
import { View } from 'react-native';

import { isTestKind, type TestFilter } from '../domain/ci/testView';
import { CiTab } from './ci/CiTab';
import { PerfTab } from './perf/PerfTab';
import { TestsTab } from './tests/TestsTab';
import { PageColumn } from './shared/layout';
import { WHOLE, type WindowPick } from './shared/WindowControl';

export type DashboardTab = 'perf' | 'ci' | 'tests';

const TABS = [{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }, { value: 'tests', label: 'Tests' }] as const;

const isTab = (v: string): v is DashboardTab => v === 'perf' || v === 'ci' || v === 'tests';

/** Perf, CI and Tests as underline tabs, each with its window control above its scroll. CI and Tests share one window over the CI runs, and the picked test run stays while another tab is shown. */
/** The Tests tab's filter from a route's search params; an unknown kind reads as flow. */
export function testFilterOf(params: { kind?: string; run?: string; job?: string }): TestFilter {
  return { kind: isTestKind(params.kind) ? params.kind : 'flow', runId: params.run ?? null, job: params.job ?? null };
}

export function DashboardsTabsScreen({ initialTab, initialFilter }: { initialTab: DashboardTab; initialFilter?: TestFilter }) {
  const breakpoint = useBreakpoint();
  const [tab, setTab] = useState<DashboardTab>(initialTab);
  const [perfWindow, setPerfWindow] = useState<WindowPick>(WHOLE);
  const [ciWindow, setCiWindow] = useState<WindowPick>(WHOLE);
  const [testFilter, setTestFilter] = useState<TestFilter>(initialFilter ?? { kind: 'flow', runId: null, job: null });
  return (
    <Stack fill surface="base" testID="DashboardsTabsScreen">
      <ScreenHeader
        glass
        testID="DashboardsTabsScreenHeader"
        title="Perf, CI and tests"
        onBack={() => {
          Logger.info('dashboards.tabs.back', { to: '/dashboards' });
          backTo('/dashboards');
        }}
      />
      <Stack paddingX="lg" testID="DashboardsTabsScreen-Controls">
        <PageColumn>
          <View style={breakpoint === 'compact' ? undefined : { width: 420 }}>
            <Tabs variant="underline" tabs={TABS} value={tab} onValueChange={(v) => { Logger.info('dashboards.tabs.tab_picked', { tab: v }); setTab(isTab(v) ? v : 'perf'); }} testID="DashboardsTabs" />
          </View>
        </PageColumn>
      </Stack>
      {tab === 'perf' ? <PerfTab window={perfWindow} onWindow={setPerfWindow} breakpoint={breakpoint} /> : null}
      {tab === 'ci' ? <CiTab window={ciWindow} onWindow={setCiWindow} breakpoint={breakpoint} /> : null}
      {tab === 'tests' ? <TestsTab filter={testFilter} onFilter={setTestFilter} window={ciWindow} onWindow={setCiWindow} breakpoint={breakpoint} /> : null}
    </Stack>
  );
}
