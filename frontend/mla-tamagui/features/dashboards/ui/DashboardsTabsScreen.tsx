import { Logger } from '@lib/logging';
import { backTo } from '@lib/navigation';
import { Stack } from '@lib/skin/layout';
import { ScreenHeader, SegmentedControl } from '@lib/skin/ui';
import { useState } from 'react';

import type { BucketRange } from '../domain/timeWindow';

import { CiTab } from './ci/CiTab';
import { PerfTab } from './perf/PerfTab';

export type DashboardTab = 'perf' | 'ci';

const TABS = [{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }] as const;

/** Perf and CI, each with its time-window strip above its scroll. Each tab keeps its own window while the other is shown. */
export function DashboardsTabsScreen({ initialTab }: { initialTab: DashboardTab }) {
  const [tab, setTab] = useState<DashboardTab>(initialTab);
  const [perfRange, setPerfRange] = useState<BucketRange | null>(null);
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
      </Stack>
      {tab === 'perf' ? <PerfTab range={perfRange} onRange={setPerfRange} /> : <CiTab range={ciRange} onRange={setCiRange} />}
    </Stack>
  );
}
