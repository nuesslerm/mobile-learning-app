import { BarChart, LineChart } from "echarts/charts";
import { GridComponent, LegendComponent, MarkAreaComponent, MarkLineComponent, TooltipComponent } from "echarts/components";
import { init, use, type EChartsCoreOption } from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import { useCallback, useEffect, useRef } from "react";
import { useReducedMotion } from "motion/react";
import { shortDate, shortTime } from "./data";

use([LineChart, BarChart, GridComponent, TooltipComponent, LegendComponent, MarkAreaComponent, MarkLineComponent, CanvasRenderer]);

/** A chart drawn from a memoized option: the ref callback owns the instance and React 19 calls its cleanup when the option changes. */
export function EChart({ option, height, label }: { option: EChartsCoreOption; height: number; label: string }) {
  const attach = useCallback((element: HTMLDivElement | null) => {
    if (!element) return;
    const chart = init(element);
    chart.setOption(option);
    const observer = new ResizeObserver(() => chart.resize());
    observer.observe(element);
    return () => {
      observer.disconnect();
      chart.dispose();
    };
  }, [option]);
  return <div ref={attach} className="trend" style={{ height }} role="img" aria-label={label} />;
}

export function Trend({
  points,
  color,
  unit,
  label,
  empty,
}: {
  points: [number, number][];
  color: string;
  unit: string;
  label: string;
  empty: string;
}) {
  const target = useRef<HTMLDivElement>(null);
  const reduced = useReducedMotion();

  useEffect(() => {
    if (!target.current || !points.length) return;
    const element = target.current;
    const chart = init(element);
    const observer = new ResizeObserver(() => chart.resize());
    observer.observe(element);
    const first = points[0][0];
    const last = points.at(-1)?.[0] ?? first;
    const withinDay = last - first < 86_400_000;
    const single = points.length === 1;
    const timeBounds = single ? { min: first - 30 * 60_000, max: first + 30 * 60_000 } : {};
    chart.setOption({
      animation: !reduced,
      animationDuration: 600,
      grid: { top: 20, right: 20, bottom: 28, left: 54 },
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
        splitNumber: 4,
        axisLabel: { color: "#a3adbf", fontSize: 11, formatter: unit ? `{value} ${unit}` : "{value}" },
        splitLine: { lineStyle: { color: "#282e3a", type: "dashed" } },
      },
      series: [{
        name: label,
        type: "line",
        data: points,
        smooth: 0.18,
        symbol: "circle",
        symbolSize: points.length <= 2 ? 8 : 6,
        showSymbol: points.length <= 24,
        lineStyle: { color, width: 2.5 },
        itemStyle: { color },
        label: single ? {
          show: true,
          position: "top",
          color,
          formatter: unit ? `${points[0][1].toFixed(1)} ${unit}` : String(points[0][1]),
        } : undefined,
        areaStyle: {
          color: {
            type: "linear", x: 0, y: 0, x2: 0, y2: 1,
            colorStops: [{ offset: 0, color: `${color}38` }, { offset: 1, color: `${color}00` }],
          },
        },
      }],
    });
    return () => {
      observer.disconnect();
      chart.dispose();
    };
  }, [points, color, unit, label, reduced]);

  const latest = points.at(-1)?.[1];
  const aria = `${label}. ${points.length} measurements.${latest != null ? ` Latest ${latest.toFixed(1)} ${unit}.` : ""}`;

  return points.length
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
}: {
  groups: BarGroup[];
  unit: string;
  empty: string;
  height?: number;
}) {
  const target = useRef<HTMLDivElement>(null);
  const reduced = useReducedMotion();
  const seriesMeta = groups[0]?.values ?? [];

  useEffect(() => {
    if (!target.current || !groups.length || !seriesMeta.length) return;
    const element = target.current;
    const chart = init(element);
    const observer = new ResizeObserver(() => chart.resize());
    observer.observe(element);
    const legendVisible = seriesMeta.length > 1;
    const rotateLabels = groups.length > 4 || groups.some((g) => g.label.length > 12);
    chart.setOption({
      animation: !reduced,
      animationDuration: 360,
      grid: { top: legendVisible ? 30 : 14, right: 16, bottom: rotateLabels ? 62 : 36, left: 48 },
      legend: legendVisible
        ? { top: 0, right: 8, textStyle: { color: "#a3adbf", fontSize: 11 }, itemWidth: 10, itemHeight: 8 }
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
        cursor: "default",
        barMaxWidth: 26,
        itemStyle: { color: meta.color, borderRadius: [4, 4, 0, 0] },
        data: groups.map((g) => g.values[idx]?.value ?? null),
      })),
    });
    return () => {
      observer.disconnect();
      chart.dispose();
    };
  }, [groups, unit, reduced]);

  return groups.length
    ? <div key="bars" ref={target} className="trend" style={{ height }} role="img" aria-label={`Comparison chart across ${groups.length} items.`} />
    : <div key="empty" className="trend empty" style={{ height }}><span className="empty-mark">—</span>{empty}</div>;
}
