import { Logger } from '@lib/logging';
import { type IconName } from '@lib/skin';
import { Icon, InsetGroup, ListItem, ScreenHeader, ScreenScroll, Text } from '@lib/skin/ui';
import { Row, Stack } from '@lib/skin/layout';
import { backTo } from '@lib/navigation';
import { router } from 'expo-router';
import type { Href } from 'expo-router';
import { useEffect, useState } from 'react';

import { useDashboardsPorts } from '../state/ports';

type DataAgeState =
  | { status: 'loading' }
  | { status: 'not-configured' }
  | { status: 'unreachable'; reason: string }
  | { status: 'ready'; ageMs: number };

function formatAge(ms: number): string {
  const seconds = Math.max(0, Math.round(ms / 1000));
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h`;
  return `${Math.floor(hours / 24)}d`;
}

function dataAgeLine(state: DataAgeState): string {
  switch (state.status) {
    case 'loading':
      return 'Checking reporting data…';
    case 'not-configured':
      return 'Reporting service is not configured.';
    case 'unreachable':
      return `Reporting service unreachable: ${state.reason}`;
    case 'ready':
      return `Data sampled ${formatAge(state.ageMs)} ago`;
  }
}

function DashboardRow({ icon, label, href, testID }: { icon: IconName; label: string; href: Href; testID: string }) {
  return (
    <ListItem
      variant="grouped"
      showChevron
      onPress={() => {
        Logger.info('dashboards.index.row_pressed', { href, label });
        router.push(href);
      }}
      testID={testID}
    >
      <Row align="center" gap="md" fill testID={`${testID}Content`}>
        <Icon name={icon} size={18} tone="muted" testID={`${testID}Icon`} />
        <Text grow testID={`${testID}Label`}>
          {label}
        </Text>
      </Row>
    </ListItem>
  );
}

export function DashboardsIndexScreen() {
  const [dataAge, setDataAge] = useState<DataAgeState>({ status: 'loading' });
  const { reportingGateway } = useDashboardsPorts();

  useEffect(() => {
    const gateway = reportingGateway;
    let cancelled = false;
    void gateway.getMetricsCurrent().then((result) => {
      if (cancelled) return;
      if (result.status === 'ready') {
        const latestTs = result.data.samples.reduce(
          (max, sample) => Math.max(max, sample.ts),
          0
        );
        setDataAge({
          status: 'ready',
          ageMs: latestTs > 0 ? Date.now() - latestTs : 0,
        });
      } else if (result.status === 'not-configured') {
        setDataAge({ status: 'not-configured' });
      } else {
        setDataAge({ status: 'unreachable', reason: result.reason });
      }
    });
    return () => {
      cancelled = true;
    };
  }, [reportingGateway]);

  return (
    <Stack fill surface="base" testID="DashboardsIndexScreen">
      <ScreenHeader
        glass
        overContent
        testID="DashboardsIndexScreenHeader"
        title="Dashboards"
        onBack={() => {
          Logger.info('dashboards.index.back', { to: '/' });
          backTo('/');
        }}
      />
      <ScreenScroll underHeader testID="DashboardsIndexScreen-ScrollView">
        <InsetGroup testID="DashboardsIndexScreen-Group">
          <DashboardRow icon="cpu" label="Infrastructure" href={'/dashboards/infra' as Href} testID="DashboardsRow-Infrastructure" />
          <DashboardRow icon="bot" label="Agents" href={'/dashboards/agents' as Href} testID="DashboardsRow-Agents" />
        </InsetGroup>
        <Text variant="muted" marginX="lg" testID="DashboardsIndexScreen-DataAgeLine">
          {dataAgeLine(dataAge)}
        </Text>
      </ScreenScroll>
    </Stack>
  );
}
