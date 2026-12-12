import type { BarChartProps, LaneChartProps, LineChartProps, PieChartProps, SparklineProps, StackedBarChartProps, TimeSeriesChartProps } from '@lib/skin';
import { BarChartView, LaneChartView, LineChartView, SparklineView } from '@lib/skin/charts';
import {
  PieChart as DesignPieChart,
  StackedBarChart as DesignStackedBarChart,
  TimeSeriesChart as DesignTimeSeriesChart,
} from '@lib/tamagui-design-system';

import { RangePills } from '../controls/pickers';
import { PlacedText } from '../layout/layout';

const INK = { Text: PlacedText };
const LANE_INK = { Text: PlacedText, RangePills };

export function BarChart(props: BarChartProps) {
  return <BarChartView {...props} ink={INK} />;
}

export function LineChart(props: LineChartProps) {
  return <LineChartView {...props} ink={INK} />;
}

export function LaneChart(props: LaneChartProps) {
  return <LaneChartView {...props} ink={LANE_INK} />;
}

export function Sparkline(props: SparklineProps) {
  return <SparklineView {...props} />;
}

export function PieChart(props: PieChartProps) {
  return <DesignPieChart data={props.data} radius={props.radius} emptyLabel={props.emptyLabel} testID={props.testID} />;
}

export function StackedBarChart(props: StackedBarChartProps) {
  return <DesignStackedBarChart data={props.data} onSegmentPress={props.onSegmentPress} height={props.height} emptyLabel={props.emptyLabel} testID={props.testID} />;
}

export function TimeSeriesChart(props: TimeSeriesChartProps) {
  return <DesignTimeSeriesChart series={props.series} threshold={props.threshold} height={props.height} emptyLabel={props.emptyLabel} testID={props.testID} />;
}
