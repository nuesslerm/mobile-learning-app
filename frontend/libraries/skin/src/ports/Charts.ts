/** What a mark of a chart stands for; the skin owns the colors. */
export type ChartColor = 'primary' | 'accent' | 'success' | 'warning' | 'destructive' | 'muted';

/** Values side by side as bars. A bar's testID is the chart's, `-Bar-` and its index. */
export interface BarChartProps {
  data: { label: string; value: number; color?: Exclude<ChartColor, 'muted'>; onPress?: () => void }[];
  height?: number;
  /** `distribution` draws many thin bars and marks the tallest. */
  variant?: 'standard' | 'distribution';
  /** Shown in place of the chart when there is no data. */
  emptyLabel?: string;
  testID?: string;
}

/** Values in order as one line. */
export interface LineChartProps {
  data: { value: number; label?: string; onPress?: () => void }[];
  color?: 'primary' | 'destructive' | 'success' | 'accent';
  height?: number;
  emptyLabel?: string;
  testID?: string;
}

/** Shares of a whole, with a legend whose rows are the reliable thing to press (`-Legend-Item-` and the index). */
export interface PieChartProps {
  data: { label: string; value: number; color?: ChartColor; onPress?: () => void }[];
  radius?: number;
  emptyLabel?: string;
  testID?: string;
}

export interface StackedBarSegment {
  key: string;
  value: number;
  color?: ChartColor;
}

export interface StackedBar {
  label: string;
  segments: StackedBarSegment[];
}

/** Bars made of parts, with each bar's parts listed under the chart (`-Bar-`, the bar's index, `-Segment-` and the part's). */
export interface StackedBarChartProps {
  data: StackedBar[];
  /** A part was pressed in the list under the chart. */
  onSegmentPress?: (bar: StackedBar, segment: StackedBarSegment) => void;
  height?: number;
  emptyLabel?: string;
  testID?: string;
}

/** Lines over time, one per series, with an optional rule at a value that matters. */
export interface TimeSeriesChartProps {
  series: { key: string; points: { t: number; v: number }[]; color?: ChartColor }[];
  threshold?: { value: number; label: string };
  height?: number;
  emptyLabel?: string;
  testID?: string;
}
