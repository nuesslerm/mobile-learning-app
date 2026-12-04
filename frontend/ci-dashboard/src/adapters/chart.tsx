import { BarChart, LineChart } from "echarts/charts";
import { GridComponent, LegendComponent, TooltipComponent } from "echarts/components";
import { init, use } from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import { useEffect, useRef } from "react";
import { useReducedMotion } from "motion/react";
import { shortDate, shortTime } from "./data";

use([LineChart, BarChart, GridComponent, TooltipComponent, LegendComponent, CanvasRenderer]);

export type TrendSeries = {
  name: string;
  color: string;
  points: [number, number][];
  area?: boolean;
};

export function Trend({
  series,
  points,
  color = "#6ee7c0",
  unit,
  label = "",
  empty,
  max,
}: {
  series?: TrendSeries[];
  points?: [number, number][];
  color?: string;
  unit: string;
  label?: string;
  empty: string;
  max?: number;
}) {
  const target = useRef<HTMLDivElement>(null);
  const reduced = useReducedMotion();
  const activeSeries: TrendSeries[] = series?.length
    ? series.filter((s) => s.points.length > 0)
    : points?.length
      ? [{ name: label, color, points, area: true }]
      : [];
  const allPoints = activeSeries.flatMap((s) => s.points).sort(([a], [b]) => a - b);

  useEffect(() => {
    if (!target.current || !allPoints.length) return;
    const element = target.current;
    const chart = init(element);
    const observer = new ResizeObserver(() => chart.resize());
    observer.observe(element);
    const first = allPoints[0][0];
    const last = allPoints.at(-1)?.[0] ?? first;
    const withinDay = last - first < 86_400_000;
    const single = allPoints.length === 1;
    const timeBounds = single ? { min: first - 30 * 60_000, max: first + 30 * 60_000 } : {};
    chart.setOption({
      animation: !reduced,
      animationDuration: 600,
      grid: { top: activeSeries.length > 1 ? 30 : 20, right: 20, bottom: 28, left: 54 },
      legend: activeSeries.length > 1
        ? { top: 0, right: 8, textStyle: { color: "#a3adbf", fontSize: 11 }, itemWidth: 10, itemHeight: 6 }
        : undefined,
      tooltip: {
        trigger: "axis",
        renderMode: "richText",
        backgroundColor: "#191e2a",
        borderColor: "#323949",
        textStyle: { color: "#e7ebf8", fontSize: 12 },
        valueFormatter: (value: string | number) => `${Number(value).toFixed(1)}${unit ? ` ${unit}` : ""}`,
      },
      xAxis: {
        type: "time",
        ...timeBounds,
        axisLine: { lineStyle: { color: "#2b3240" } },
        axisTick: { show: false },
        axisLabel: { color: "#a3adbf", fontSize: 11, hideOverlap: true, formatter: (time: number) => (withinDay ? shortTime : shortDate).format(time) },
        splitLine: { show: false },
      },
      yAxis: {
        type: "value",
        min: 0,
        ...(max != null ? { max } : {}),
        splitNumber: 4,
        axisLabel: { color: "#a3adbf", fontSize: 11, formatter: unit ? `{value} ${unit}` : "{value}" },
        splitLine: { lineStyle: { color: "#282e3a", type: "dashed" } },
      },
      series: activeSeries.map((s) => ({
        name: s.name,
        type: "line",
        data: s.points,
        smooth: 0.18,
        symbol: "circle",
        symbolSize: s.points.length <= 2 ? 8 : 6,
        showSymbol: s.points.length <= 24,
        lineStyle: { color: s.color, width: 2.5 },
        itemStyle: { color: s.color },
        label: s.points.length === 1 && activeSeries.length === 1 ? {
          show: true,
          position: "top",
          color: s.color,
          formatter: unit ? `${s.points[0][1].toFixed(1)} ${unit}` : String(s.points[0][1]),
        } : undefined,
        areaStyle: s.area ? {
          color: {
            type: "linear", x: 0, y: 0, x2: 0, y2: 1,
            colorStops: [{ offset: 0, color: `${s.color}38` }, { offset: 1, color: `${s.color}00` }],
          },
        } : undefined,
      })),
    });
    return () => {
      observer.disconnect();
      chart.dispose();
    };
  }, [series, points, color, unit, label, reduced, max, allPoints.length]);

  const latest = activeSeries[0]?.points.at(-1)?.[1];
  const aria = activeSeries.length
    ? `${activeSeries.map((s) => s.name).join(", ")}. ${allPoints.length} measurements.${latest != null ? ` Latest ${latest.toFixed(1)} ${unit}.` : ""}`
    : empty;

  return allPoints.length
    ? <div key="chart" ref={target} className="trend" role="img" aria-label={aria} />
    : <div key="empty" className="trend empty"><span className="empty-mark">—</span>{empty}</div>;
}

export type BarGroup = {
  label: string;
  values: { name: string; value: number | null; color: string }[];
};

export function BarCompare({
  groups,
  unit,
  empty,
  height = 240,
  stacked = false,
  showLegend = true,
  onBarClick,
}: {
  groups: BarGroup[];
  unit: string;
  empty: string;
  height?: number;
  stacked?: boolean;
  showLegend?: boolean;
  onBarClick?: (index: number, label: string, seriesName?: string) => void;
}) {
  const target = useRef<HTMLDivElement>(null);
  const reduced = useReducedMotion();
  const seriesMeta = groups[0]?.values ?? [];
  const clickRef = useRef(onBarClick);
  clickRef.current = onBarClick;

  useEffect(() => {
    if (!target.current || !groups.length || !seriesMeta.length) return;
    const element = target.current;
    const chart = init(element);
    const observer = new ResizeObserver(() => chart.resize());
    observer.observe(element);
    chart.on("click", (params) => {
      if (typeof params.dataIndex === "number" && clickRef.current) {
        clickRef.current(params.dataIndex, String(params.name ?? ""), params.seriesName);
      }
    });
    const legendVisible = showLegend && seriesMeta.length > 1;
    const rotateLabels = groups.length > 4 || groups.some((g) => g.label.length > 12);
    chart.setOption({
      animation: !reduced,
      animationDuration: 360,
      grid: { top: legendVisible ? 30 : 14, right: 16, bottom: rotateLabels ? 62 : 36, left: 48 },
      legend: legendVisible
        ? { top: 0, right: 8, selectedMode: clickRef.current ? false : true, textStyle: { color: "#a3adbf", fontSize: 11 }, itemWidth: 10, itemHeight: 8 }
        : undefined,
      tooltip: {
        trigger: "axis",
        axisPointer: { type: "shadow" },
        renderMode: "richText",
        backgroundColor: "#191e2a",
        borderColor: "#323949",
        textStyle: { color: "#e7ebf8", fontSize: 12 },
        valueFormatter: (value: string | number | null) => value == null ? "—" : `${Number(value).toFixed(1)}${unit ? ` ${unit}` : ""}`,
      },
      xAxis: {
        type: "category",
        data: groups.map((g) => g.label),
        axisLine: { lineStyle: { color: "#2b3240" } },
        axisTick: { show: false },
        axisLabel: {
          color: "#a3adbf",
          fontSize: 11,
          interval: 0,
          rotate: rotateLabels ? 22 : 0,
          formatter: (val: string) => (val.length > 20 ? `${val.slice(0, 18)}…` : val),
        },
      },
      yAxis: {
        type: "value",
        min: 0,
        splitNumber: 4,
        axisLabel: { color: "#a3adbf", fontSize: 11, formatter: unit ? `{value} ${unit}` : "{value}" },
        splitLine: { lineStyle: { color: "#282e3a", type: "dashed" } },
      },
      series: seriesMeta.map((meta, idx) => ({
        name: meta.name,
        type: "bar",
        cursor: clickRef.current ? "pointer" : "default",
        ...(stacked ? { stack: "total" } : {}),
        barMaxWidth: stacked ? 34 : 26,
        itemStyle: { color: meta.color, borderRadius: stacked ? (idx === seriesMeta.length - 1 ? [4, 4, 0, 0] : [0, 0, 0, 0]) : [4, 4, 0, 0] },
        data: groups.map((g) => g.values[idx]?.value ?? null),
      })),
    });
    return () => {
      observer.disconnect();
      chart.dispose();
    };
  }, [groups, unit, reduced, stacked, showLegend]);

  return groups.length
    ? <div key="bars" ref={target} className="trend" style={{ height, cursor: onBarClick ? "pointer" : undefined }} role="img" aria-label={`Comparison chart across ${groups.length} items.`} />
    : <div key="empty" className="trend empty" style={{ height }}><span className="empty-mark">—</span>{empty}</div>;
}
