import type { ReactNode } from 'react';
import { createElement } from 'react';

import type { StubOf } from './types';

// victory-native draws through @shopify/react-native-skia, which has no runtime in jsdom. The chart's own logic
// (targets, press wiring, empty state) lives outside the canvas, so the canvas marks are inert; pixels are the visual judge's job.
const mark = (name: string) => {
  const Mark = () => createElement('span', { 'data-chart-mark': name });
  Mark.displayName = `Victory(${name})`;
  return Mark;
};
// the chart hands its children the scales that place a value on the canvas (a threshold's rule is drawn with one); here a value is its own place
const scale = (value: number) => value;
const bounds = { left: 0, right: 300, top: 0, bottom: 200 };

type ChartProps = {
  children?: ReactNode | ((args: unknown) => ReactNode);
  data?: unknown;
  onChartBoundsChange?: (b: typeof bounds) => void;
  onScaleChange?: (x: typeof scale, y: typeof scale) => void;
};

export const CartesianChart = ({ children, data, onChartBoundsChange, onScaleChange }: ChartProps) =>
  createElement(
    'div',
    {
      'data-chart': 'CartesianChart',
      'data-points': Array.isArray(data) ? data.length : 0,
      ref: (canvas: HTMLDivElement | null) => {
        if (!canvas) return;
        onChartBoundsChange?.(bounds);
        onScaleChange?.(scale, scale);
      },
    },
    typeof children === 'function'
      ? children({ points: {}, chartBounds: bounds, canvasSize: { width: 300, height: 200 }, xScale: scale, yScale: scale })
      : children
  );
export const PolarChart = ({ children }: { children?: ReactNode }) => createElement('div', { 'data-chart': 'PolarChart' }, children);

const mod = {
  CartesianChart,
  PolarChart,
  Bar: mark('Bar'),
  BarGroup: mark('BarGroup'),
  StackedBar: mark('StackedBar'),
  StackedArea: mark('StackedArea'),
  Line: mark('Line'),
  Area: mark('Area'),
  Scatter: mark('Scatter'),
  Pie: { Chart: mark('Pie.Chart'), Slice: mark('Pie.Slice') },
  useChartPressState: () => ({ state: { x: { value: { value: 0 } }, y: {} }, isActive: false }),
} satisfies StubOf<typeof import('victory-native')>;

export default mod;
export const { Bar, BarGroup, StackedBar, StackedArea, Line, Area, Scatter, Pie, useChartPressState } = mod;
