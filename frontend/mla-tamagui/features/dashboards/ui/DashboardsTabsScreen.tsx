import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, ScreenScroll, SegmentedControl } from '@lib/skin/ui';
import { useState } from 'react';

import { PERIODS, type Period } from '../domain/period';

import { CiTab } from './ci/CiTab';
import { PerfTab } from './perf/PerfTab';

export type DashboardTab = 'perf' | 'ci';

const TABS = [{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }] as const;

/** Perf and CI, each one scrolling column of cards. The tab and period controls stay above the scroll, so they are always in reach. */
export function DashboardsTabsScreen({ initialTab }: { initialTab: DashboardTab }) {
  const [tab, setTab] = useState<DashboardTab>(initialTab);
  const [period, setPeriod] = useState<Period>('W');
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
      <Stack gap="sm" paddingX="lg" paddingBottom="sm" testID="DashboardsTabsScreen-Controls">
        <SegmentedControl options={TABS} value={tab} onChange={(v) => { Logger.info('dashboards.tabs.tab_picked', { tab: v }); setTab(v === 'ci' ? 'ci' : 'perf'); }} testID="DashboardsTabs" />
        <SegmentedControl
          options={PERIODS}
          value={period}
          density="compact"
          onChange={(v) => { Logger.info('dashboards.tabs.period_picked', { period: v }); setPeriod(PERIODS.find((p) => p.value === v)?.value ?? 'W'); }}
          testID="DashboardsPeriod"
        />
      </Stack>
      <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
        {tab === 'perf' ? <PerfTab period={period} /> : <CiTab period={period} />}
      </ScreenScroll>
    </Stack>
  );
}
