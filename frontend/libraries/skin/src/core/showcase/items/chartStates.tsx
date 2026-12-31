import type { BarChartProps, LaneChartProps, LineChartProps, SparklineProps } from '../../../ports/Charts';
import { useSkin } from '../../SkinContext';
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
