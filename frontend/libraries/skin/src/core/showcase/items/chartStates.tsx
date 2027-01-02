import type { BarChartProps, LaneChartProps, LineChartProps, PieChartProps, SparklineProps, StackedBarChartProps, TimeSeriesChartProps } from '../../../ports/Charts';
import { useSkin } from '../../SkinContext';
import { stateItem } from '../stateItem';
import { fill, states } from './basicStates';
import { FRAMES, min, ms, RUNTIME, STAMPS, TRACE, TRACE_LANES } from './charts';

type Bars = Omit<BarChartProps, 'data' | 'formatValue'>;

function BarChartState(props: Bars) {
  const skin = useSkin();
  return <skin.BarChart {...props} data={RUNTIME} formatValue={min} />;
}

export const BAR_CHART_STATES = fill(
  states<Bars>(BarChartState, [
    { id: 'plain' },
    { id: 'with-header', header: { title: 'CI runtime', value: min(30.2), delta: { label: '-4%' }, caption: 'Average this week' } },
    { id: 'with-threshold', thresholds: [{ value: 35, label: 'Budget' }] },
    { id: 'distribution', variant: 'distribution' },
  ]),
);

type Line = Omit<LineChartProps, 'data' | 'formatValue'>;
const POINTS = FRAMES.map((value, at) => ({ value, label: STAMPS[at] }));

function LineChartState(props: Line) {
  const skin = useSkin();
  return <skin.LineChart {...props} data={POINTS} formatValue={ms} />;
}

export const LINE_CHART_STATES = fill(
  states<Line>(LineChartState, [
    { id: 'plain' },
    { id: 'with-header', header: { title: 'Frame time p95', value: ms(18.8), delta: { label: '+8% vs last week', emphasis: true }, caption: 'Latest run' } },
    { id: 'with-threshold-and-band', thresholds: [{ value: 16.7, label: '60 Hz' }], band: { low: 19.5, high: 23.4, label: 'Middle half' }, fromZero: true },
    { id: 'with-times', xLabels: { start: STAMPS[0] ?? '', end: STAMPS[STAMPS.length - 1] ?? '' } },
    { id: 'success', color: 'success' },
  ]),
);

type Spark = Omit<SparklineProps, 'values' | 'testID'>;

function SparklineState(props: Spark) {
  const skin = useSkin();
  return <skin.Sparkline {...props} values={FRAMES} />;
}

export const SPARKLINE_STATES = states<Spark>(SparklineState, [
  { id: 'default' },
  { id: 'success', color: 'success' },
  { id: 'wide', width: 120, height: 32 },
]);

type Lanes = Pick<LaneChartProps, 'selectedKey' | 'summary'>;

function LaneChartState(props: Lanes) {
  const skin = useSkin();
  return <skin.LaneChart {...props} lanes={TRACE_LANES} segments={TRACE} />;
}

export const LANE_CHART_STATES = fill(
  states<Lanes>(LaneChartState, [
    { id: 'default' },
    { id: 'picked', selectedKey: 'boot' },
    { id: 'with-summary', summary: 'Six steps over 40 minutes' },
  ]),
);

const SOLVED: PieChartProps['data'] = [
  { label: 'Easy', value: 24, color: 'success' },
  { label: 'Medium', value: 31, color: 'warning' },
  { label: 'Hard', value: 9, color: 'destructive' },
];

type Pie = Pick<PieChartProps, 'data' | 'radius' | 'emptyLabel'>;

function PieChartState(props: Pie) {
  const skin = useSkin();
  return <skin.PieChart {...props} />;
}

export const PieChartItem = stateItem(
  { id: 'pie-chart', group: 'charts', title: 'PieChart' },
  fill(states<Pie>(PieChartState, [{ id: 'default', data: SOLVED }, { id: 'small', data: SOLVED, radius: 48 }, { id: 'empty', data: [], emptyLabel: 'Nothing solved yet' }])),
);

const TOKENS: StackedBarChartProps['data'] = [
  { label: 'Mon', segments: [{ key: 'Input', value: 120, color: 'primary' }, { key: 'Output', value: 45, color: 'accent' }] },
  { label: 'Tue', segments: [{ key: 'Input', value: 80, color: 'primary' }, { key: 'Output', value: 70, color: 'accent' }] },
  { label: 'Wed', segments: [{ key: 'Input', value: 150, color: 'primary' }, { key: 'Output', value: 30, color: 'accent' }] },
];

type Stacked = Pick<StackedBarChartProps, 'data' | 'emptyLabel'>;

function StackedBarChartState(props: Stacked) {
  const skin = useSkin();
  return <skin.StackedBarChart {...props} />;
}

export const StackedBarChartItem = stateItem(
  { id: 'stacked-bar-chart', group: 'charts', title: 'StackedBarChart' },
  fill(states<Stacked>(StackedBarChartState, [{ id: 'default', data: TOKENS }, { id: 'empty', data: [], emptyLabel: 'No tokens spent' }])),
);

const LOAD: TimeSeriesChartProps['series'] = [
  { key: 'gateway', color: 'primary', points: [10, 35, 60, 85, 40, 55].map((v, t) => ({ t, v })) },
  { key: 'worker', color: 'accent', points: [50, 52, 58, 61, 66, 70].map((v, t) => ({ t, v })) },
];

type Series = Pick<TimeSeriesChartProps, 'series' | 'threshold' | 'emptyLabel'>;

function TimeSeriesChartState(props: Series) {
  const skin = useSkin();
  return <skin.TimeSeriesChart {...props} />;
}

export const TimeSeriesChartItem = stateItem(
  { id: 'time-series-chart', group: 'charts', title: 'TimeSeriesChart' },
  fill(
    states<Series>(TimeSeriesChartState, [
      { id: 'default', series: LOAD },
      { id: 'with-threshold', series: LOAD, threshold: { value: 80, label: '80 %' } },
      { id: 'empty', series: [], emptyLabel: 'No samples yet' },
    ]),
  ),
);
