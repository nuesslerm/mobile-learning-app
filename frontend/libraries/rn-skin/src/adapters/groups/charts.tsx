import type { Skin } from '@lib/skin';

import { BarChart, LaneChart, LineChart, PieChart, Sparkline, StackedBarChart, TimeSeriesChart } from '../layout/charts';

export const chartsEntries: Partial<Skin> = { BarChart, LineChart, Sparkline, LaneChart, PieChart, StackedBarChart, TimeSeriesChart };
