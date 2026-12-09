/** What a mark of a chart stands for; the skin owns the colors. */
export type ChartColor = 'primary' | 'accent' | 'success' | 'warning' | 'destructive' | 'muted';

/** The headline over a chart: what it shows, its value and how that moved. While a point is scrubbed, the value and caption show that point instead. */
export interface ChartHeader {
  title?: string;
  value: string;
  /** The change, e.g. "+12%". `emphasis` accents a change worth a look; a chart never colours a change as good or bad. */
  delta?: { label: string; emphasis?: boolean };
  /** Under the value, e.g. the period it covers. */
  caption?: string;
}

/** A dashed rule at a value that matters, labelled in a legend under the plot. */
export interface ChartRule {
  value: number;
  label: string;
}

/** A shaded stretch of the scale, e.g. the middle half of the values. */
export interface ChartBand {
  low: number;
  high: number;
  label?: string;
}

/** What the line and bar charts share: a header, a light grid with its labels at the right, rules, a scrub readout and a sentence that says what the chart shows. */
interface ChartFrameProps {
  header?: ChartHeader;
  /** How a value reads on the axis, in the readout and aloud; a plain number when left out. */
  formatValue?: (value: number) => string;
  /** How a value reads on the axis at the right, where room is short; `formatValue` when left out. */
  formatAxis?: (value: number) => string;
  /** A rule's testID is the chart's, `-Threshold-` and its index; its text is the label, a dot and the value. */
  thresholds?: readonly ChartRule[];
  /** Under the plot at its left and right ends. */
  xLabels?: { start: string; end: string };
  /** Shown under the chart and read aloud (`-Summary`); a sentence from the data when left out. */
  summary?: string;
  height?: number;
  /** Shown in place of the chart when there is no data (`-Empty`). */
  emptyLabel?: string;
  testID?: string;
}

/** Values side by side as bars. A bar's testID is the chart's, `-Bar-` and its index; pressing or hovering one shows it in the readout. */
export interface BarChartProps extends ChartFrameProps {
  data: { label: string; value: number; color?: Exclude<ChartColor, 'muted'>; onPress?: () => void }[];
  /** `distribution` draws many thin bars and marks the tallest. */
  variant?: 'standard' | 'distribution';
}

/** Values in order as one line. A point's testID is the chart's, `-Point-` and its index; a press, a hover, a drag or the arrow keys scrub it into the readout (`-Readout`). */
export interface LineChartProps extends ChartFrameProps {
  data: { value: number; label?: string; onPress?: () => void }[];
  color?: 'primary' | 'destructive' | 'success' | 'accent';
  band?: ChartBand;
  /** The scale starts at zero instead of near the lowest value. */
  fromZero?: boolean;
}

/** Values in order as a thin line with its last value dotted, scaled to its own range; no axis and no readout. */
export interface SparklineProps {
  values: readonly number[];
  /** Points, or the full width of the room it is given. */
  width?: number | '100%';
  height?: number;
  color?: ChartColor;
  /** Read aloud; the count of points when left out. */
  accessibilityLabel?: string;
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
