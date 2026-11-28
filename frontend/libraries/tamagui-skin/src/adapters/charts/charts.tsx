import type { BarChartProps, LineChartProps, PieChartProps, StackedBarChartProps, TimeSeriesChartProps } from '@lib/skin';
import {
  BarChart as DesignBarChart,
  LineChart as DesignLineChart,
  PieChart as DesignPieChart,
  StackedBarChart as DesignStackedBarChart,
  TimeSeriesChart as DesignTimeSeriesChart,
} from '@lib/tamagui-design-system';

export function BarChart(props: BarChartProps) {
  return <DesignBarChart data={props.data} height={props.height} variant={props.variant} emptyLabel={props.emptyLabel} testID={props.testID} />;
}

export function LineChart(props: LineChartProps) {
  return <DesignLineChart data={props.data} color={props.color} height={props.height} emptyLabel={props.emptyLabel} testID={props.testID} />;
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
