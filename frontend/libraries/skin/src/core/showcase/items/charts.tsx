import { useState } from 'react';

import { useSkin } from '../../SkinContext';
import { ShowcaseCompare } from '../showcaseEnv';

export const FRAMES = [18.2, 17.9, 21.4, 19.8, 24.6, 22.1, 20.3, 26.8, 23.4, 21.9, 19.5, 18.8];
export const STAMPS = FRAMES.map((_, i) => `0${1 + Math.floor(i / 2)} Dec ${i % 2 === 0 ? '09' : '17'}:00`);
export const RUNTIME = [
  { label: 'Mon', value: 24.5 },
  { label: 'Tue', value: 31.2 },
  { label: 'Wed', value: 27.8 },
  { label: 'Thu', value: 38.4 },
  { label: 'Fri', value: 29.1 },
];
export const ms = (v: number) => `${v.toFixed(1)} ms`;
export const min = (v: number) => `${v.toFixed(0)}m`;

export function TabsItem() {
  const skin = useSkin();
  const [section, setSection] = useState('perf');
  const [pane, setPane] = useState('steps');
  return (
    <ShowcaseCompare
      itemId="tabs"
      testID="ShowcaseTabs"
      preview={
        <skin.Stack gap="md">
          <skin.Text variant="muted">underline: a screen's top-level sections</skin.Text>
          <skin.Tabs variant="underline" tabs={[{ value: 'perf', label: 'Perf' }, { value: 'ci', label: 'CI' }, { value: 'infra', label: 'Infra' }]} value={section} onValueChange={setSection} testID="ShowcaseTabs-Underline" />
          <skin.Text variant="muted">track (default)</skin.Text>
          <skin.Tabs tabs={[{ value: 'steps', label: 'Steps' }, { value: 'runs', label: 'Runs' }]} value={pane} onValueChange={setPane} testID="ShowcaseTabs-Track" />
        </skin.Stack>
      }
    />
  );
}

export function RangePillsItem() {
  const skin = useSkin();
  const [range, setRange] = useState<string | null>('1w');
  return (
    <ShowcaseCompare
      itemId="range-pills"
      testID="ShowcaseRangePills"
      preview={
        <skin.Stack gap="sm">
          <skin.RangePills
            options={[{ value: '1d', label: '1D' }, { value: '1w', label: '1W' }, { value: '1m', label: '1M' }, { value: '3m', label: '3M' }, { value: 'all', label: 'All' }]}
            value={range}
            onChange={setRange}
            accessibilityLabel="Time range"
            testID="ShowcaseRangePills-Row"
          />
          <skin.Text variant="muted" testID="ShowcaseRangePills-Picked">{`Picked: ${range ?? 'none'}`}</skin.Text>
        </skin.Stack>
      }
    />
  );
}

export function LineChartItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="line-chart"
      testID="ShowcaseLineChart"
      preview={
        <skin.LineChart
          data={FRAMES.map((value, i) => ({ value, label: STAMPS[i] }))}
          header={{ title: 'Frame time p95', value: ms(FRAMES[FRAMES.length - 1]!), delta: { label: '+8% vs last week', emphasis: true }, caption: 'Latest run' }}
          formatValue={ms}
          thresholds={[{ value: 16.7, label: '60 Hz' }]}
          band={{ low: 19.5, high: 23.4, label: 'Middle half' }}
          fromZero
          xLabels={{ start: STAMPS[0]!, end: STAMPS[STAMPS.length - 1]! }}
          testID="ShowcaseLineChart-Plot"
        />
      }
    />
  );
}

export function BarChartItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="bar-chart"
      testID="ShowcaseBarChart"
      preview={
        <skin.BarChart
          data={RUNTIME}
          header={{ title: 'CI runtime', value: min(30.2), delta: { label: '-4%' }, caption: 'Average this week' }}
          formatValue={min}
          thresholds={[{ value: 35, label: 'Budget' }]}
          testID="ShowcaseBarChart-Plot"
        />
      }
    />
  );
}

export function SparklineItem() {
  const skin = useSkin();
  return (
    <ShowcaseCompare
      itemId="sparkline"
      testID="ShowcaseSparkline"
      preview={
        <skin.Row gap="lg" align="center">
          <skin.Sparkline values={FRAMES} testID="ShowcaseSparkline-Default" />
          <skin.Sparkline values={[...FRAMES].reverse()} color="success" width={120} height={32} testID="ShowcaseSparkline-Wide" />
        </skin.Row>
      }
    />
  );
}

const T0 = 1_796_820_000;
export const TRACE_LANES = [
  { key: 'plan', label: 'plan', group: 'Jobs' },
  { key: 'build', label: 'build', group: 'Jobs' },
  { key: 'e2e', label: 'e2e-tests', group: 'Jobs' },
  { key: 'setup', label: 'Set up', color: 'accent', group: 'Steps of e2e-tests' },
  { key: 'boot', label: 'Boot the simulator', color: 'accent', group: 'Steps of e2e-tests' },
  { key: 'run', label: 'Run journeys', color: 'accent', group: 'Steps of e2e-tests' },
] as const;
export const TRACE = [
  { key: 'plan', lane: 'plan', start: T0, end: T0 + 60, label: 'plan' },
  { key: 'build', lane: 'build', start: T0 + 62, end: T0 + 540, label: 'build' },
  { key: 'e2e', lane: 'e2e', start: T0 + 545, end: T0 + 2400, label: 'e2e-tests' },
  { key: 'setup', lane: 'setup', start: T0 + 545, end: T0 + 700, label: 'Set up' },
  { key: 'boot', lane: 'boot', start: T0 + 700, end: T0 + 1100, label: 'Boot the simulator' },
  { key: 'run', lane: 'run', start: T0 + 1100, end: T0 + 2400, label: 'Run journeys' },
];

export function LaneChartItem() {
  const skin = useSkin();
  const [picked, setPicked] = useState('none');
  return (
    <ShowcaseCompare
      itemId="lane-chart"
      testID="ShowcaseLaneChart"
      preview={
        <skin.Stack gap="sm">
          <skin.LaneChart lanes={TRACE_LANES} segments={TRACE} onSegmentPress={(s) => setPicked(s.label)} testID="ShowcaseLaneChart-Plot" />
          <skin.Text variant="muted" testID="ShowcaseLaneChart-Picked">{`Picked: ${picked}`}</skin.Text>
        </skin.Stack>
      }
    />
  );
}
