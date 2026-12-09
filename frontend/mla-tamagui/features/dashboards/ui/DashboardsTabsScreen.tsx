import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, ScreenScroll, SegmentedControl } from '@lib/skin/ui';
import { useState } from 'react';

import { PERIODS, type Period } from '../domain/period';
import type { BucketRange } from '../domain/timeWindow';

import { CiTab } from './ci/CiTab';
import { PerfTab } from './perf/PerfTab';

export type DashboardTab = 'perf' | 'ci';

const TABS = [{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }] as const;

/** Perf and CI. The tab control stays above the scroll; each tab keeps its own window when the other is shown. */
export function DashboardsTabsScreen({ initialTab }: { initialTab: DashboardTab }) {
  const [tab, setTab] = useState<DashboardTab>(initialTab);
  const [period, setPeriod] = useState<Period>('W');
  const [ciRange, setCiRange] = useState<BucketRange | null>(null);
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
        {tab === 'perf' ? (
          <SegmentedControl
            options={PERIODS}
            value={period}
            density="compact"
            onChange={(v) => { Logger.info('dashboards.tabs.period_picked', { period: v }); setPeriod(PERIODS.find((p) => p.value === v)?.value ?? 'W'); }}
            testID="DashboardsPeriod"
          />
        ) : null}
      </Stack>
      {tab === 'perf' ? (
        <ScreenScroll testID="DashboardsTabsScreen-ScrollView">
          <PerfTab period={period} />
        </ScreenScroll>
      ) : (
        <CiTab range={ciRange} onRange={setCiRange} />
      )}
    </Stack>
  );
}
