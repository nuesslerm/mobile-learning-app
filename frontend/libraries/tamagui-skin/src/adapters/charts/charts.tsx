import type { BarChartProps, LineChartProps, PieChartProps, SparklineProps, StackedBarChartProps, TimeSeriesChartProps } from '@lib/skin';
import { BarChartView, LineChartView, SparklineView } from '@lib/skin/charts';
import {
  PieChart as DesignPieChart,
  StackedBarChart as DesignStackedBarChart,
  TimeSeriesChart as DesignTimeSeriesChart,
} from '@lib/tamagui-design-system';

import { PlacedText } from '../layout/layout';

const INK = { Text: PlacedText };

export function BarChart(props: BarChartProps) {
  return <BarChartView {...props} ink={INK} />;
}

export function LineChart(props: LineChartProps) {
  return <LineChartView {...props} ink={INK} />;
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
