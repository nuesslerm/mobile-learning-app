import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useBreakpoint } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, Tabs } from '@lib/skin/ui';
import { useState } from 'react';
import { View } from 'react-native';

import { isTestKind, type TestFilter } from '../domain/ci/testView';
import { flowLayoutOf, type FlowLayout } from '../domain/flowLayouts';
import { CiTab } from './ci/CiTab';
import { FlowsTab } from './flows/FlowsTab';
import { PerfTab } from './perf/PerfTab';
import { TestsTab } from './tests/TestsTab';
import { TracesTab } from './traces/TracesTab';
import { PageColumn } from './shared/layout';
import { WHOLE, type WindowPick } from './shared/WindowControl';

const TABS = [
  { value: 'perf', label: 'Perf' },
  { value: 'ci', label: 'CI' },
  { value: 'tests', label: 'Tests' },
  { value: 'traces', label: 'Traces' },
  { value: 'flows', label: 'Flows' },
] as const;

export type DashboardTab = (typeof TABS)[number]['value'];

const isTab = (v: string): v is DashboardTab => TABS.some(({ value }) => value === v);

/** The Tests tab's filter from a route's search params; an unknown kind reads as flow. */
export function testFilterOf(params: { kind?: string; run?: string; job?: string }): TestFilter {
  return { kind: isTestKind(params.kind) ? params.kind : 'flow', runId: params.run ?? null, job: params.job ?? null };
}

export { flowLayoutOf };

export function DashboardsTabsScreen({ initialTab, initialFilter, flowLayout }: { initialTab: DashboardTab; initialFilter?: TestFilter; flowLayout?: FlowLayout }) {
  const breakpoint = useBreakpoint();
  const [tab, setTab] = useState<DashboardTab>(initialTab);
  const [openedFlows, setOpenedFlows] = useState(initialTab === 'flows');
  const [perfWindow, setPerfWindow] = useState<WindowPick>(WHOLE);
  const [ciWindow, setCiWindow] = useState<WindowPick>(WHOLE);
  const [testFilter, setTestFilter] = useState<TestFilter>(initialFilter ?? { kind: 'flow', runId: null, job: null });
  return (
    <Stack fill surface="base" testID="DashboardsTabsScreen">
      <ScreenHeader
        glass
        testID="DashboardsTabsScreenHeader"
        title="Reports"
        onBack={() => {
          Logger.info('dashboards.tabs.back', { to: '/dashboards' });
          backTo('/dashboards');
        }}
      />
      <Stack paddingX="lg" testID="DashboardsTabsScreen-Controls">
        <PageColumn>
          <View style={breakpoint === 'compact' ? undefined : { width: 520 }}>
            <Tabs
              variant="underline"
              tabs={TABS}
              value={tab}
              onValueChange={(value) => {
                Logger.info('dashboards.tabs.tab_picked', { tab: value });
                if (value === 'flows') setOpenedFlows(true);
                setTab(isTab(value) ? value : 'perf');
              }}
              testID="DashboardsTabs"
            />
          </View>
        </PageColumn>
      </Stack>
      {tab === 'perf' ? <PerfTab window={perfWindow} onWindow={setPerfWindow} breakpoint={breakpoint} /> : null}
      {tab === 'ci' ? <CiTab window={ciWindow} onWindow={setCiWindow} breakpoint={breakpoint} /> : null}
      {tab === 'tests' ? <TestsTab filter={testFilter} onFilter={setTestFilter} window={ciWindow} onWindow={setCiWindow} breakpoint={breakpoint} /> : null}
      {tab === 'traces' ? <TracesTab breakpoint={breakpoint} /> : null}
      {openedFlows ? <FlowsTab active={tab === 'flows'} fixedLayout={flowLayout} /> : null}
    </Stack>
  );
}
