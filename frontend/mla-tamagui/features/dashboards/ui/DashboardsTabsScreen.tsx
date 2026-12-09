import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { useBreakpoint } from '@lib/skin';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, Tabs } from '@lib/skin/ui';
import { useState } from 'react';
import { View } from 'react-native';

import { CiTab } from './ci/CiTab';
import { PerfTab } from './perf/PerfTab';
import { PageColumn } from './shared/layout';
import { WHOLE, type WindowPick } from './shared/WindowControl';

export type DashboardTab = 'perf' | 'ci';

const TABS = [{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }] as const;

/** Perf and CI as underline tabs, each with its window control above its scroll. Each tab keeps its own window while the other is shown. */
export function DashboardsTabsScreen({ initialTab }: { initialTab: DashboardTab }) {
  const breakpoint = useBreakpoint();
  const [tab, setTab] = useState<DashboardTab>(initialTab);
  const [perfWindow, setPerfWindow] = useState<WindowPick>(WHOLE);
  const [ciWindow, setCiWindow] = useState<WindowPick>(WHOLE);
  return (
    <Stack fill surface="base" testID="DashboardsTabsScreen">
      <ScreenHeader
        glass
        testID="DashboardsTabsScreenHeader"
        title="Perf and CI"
        onBack={() => {
          Logger.info('dashboards.tabs.back', { to: '/dashboards' });
          backTo('/dashboards');
        }}
      />
      <Stack paddingX="lg" testID="DashboardsTabsScreen-Controls">
        <PageColumn>
          <View style={breakpoint === 'compact' ? undefined : { width: 320 }}>
            <Tabs variant="underline" tabs={TABS} value={tab} onValueChange={(v) => { Logger.info('dashboards.tabs.tab_picked', { tab: v }); setTab(v === 'ci' ? 'ci' : 'perf'); }} testID="DashboardsTabs" />
          </View>
        </PageColumn>
      </Stack>
      {tab === 'perf' ? <PerfTab window={perfWindow} onWindow={setPerfWindow} breakpoint={breakpoint} /> : <CiTab window={ciWindow} onWindow={setCiWindow} breakpoint={breakpoint} />}
    </Stack>
  );
}
