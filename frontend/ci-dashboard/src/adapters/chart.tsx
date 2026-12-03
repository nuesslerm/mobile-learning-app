import { LineChart } from "echarts/charts";
import { GridComponent, TooltipComponent } from "echarts/components";
import { init, use } from "echarts/core";
import { CanvasRenderer } from "echarts/renderers";
import { useEffect, useRef } from "react";
import { useReducedMotion } from "motion/react";
import { shortDate, shortTime } from "./data";

use([LineChart, GridComponent, TooltipComponent, CanvasRenderer]);

export function Trend({ points, color, unit, label, empty }: {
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
    const withinDay = (points.at(-1)?.[0] ?? first) - first < 86_400_000;
    const timeBounds = points.length === 1 ? { min: first - 30 * 60_000, max: first + 30 * 60_000 } : {};
    chart.setOption({
      animation: !reduced,
      animationDuration: 700,
      grid: { top: 20, right: 24, bottom: 32, left: 52 },
      tooltip: {
        trigger: "axis",
        renderMode: "richText",
        backgroundColor: "#191e2a",
        borderColor: "#323949",
        textStyle: { color: "#e7ebf8" },
        valueFormatter: (value: string | number) => `${Number(value).toFixed(1)} ${unit}`,
      },
      xAxis: {
        type: "time",
        ...timeBounds,
        axisLine: { lineStyle: { color: "#2b3240" } },
        axisTick: { show: false },
        axisLabel: { color: "#a3adbf", hideOverlap: true, formatter: (time: number) => (withinDay ? shortTime : shortDate).format(time) },
        splitLine: { show: false },
      },
      yAxis: {
        type: "value",
        min: 0,
        splitNumber: 4,
        axisLabel: { color: "#a3adbf", formatter: `{value} ${unit}` },
        splitLine: { lineStyle: { color: "#282e3a", type: "dashed" } },
      },
      series: [{
        name: label,
        type: "line",
        data: points,
        smooth: 0.18,
        symbol: "circle",
        symbolSize: 8,
        showSymbol: points.length <= 24,
        lineStyle: { color, width: 3 },
        itemStyle: { color },
        label: points.length === 1 ? {
          show: true, position: "top", color, formatter: unit ? `${points[0][1].toFixed(1)} ${unit}` : String(points[0][1]),
        } : undefined,
        areaStyle: {
          color: { type: "linear", x: 0, y: 0, x2: 0, y2: 1, colorStops: [
            { offset: 0, color: `${color}45` },
            { offset: 1, color: `${color}00` },
          ] },
        },
      }],
    });
    return () => {
      observer.disconnect();
      chart.dispose();
    };
  }, [points, color, unit, label, reduced]);

  return points.length
    ? <div key="chart" ref={target} className="trend" role="img" aria-label={`${label}. ${points.length} measurements. Latest ${points.at(-1)?.[1].toFixed(1)} ${unit}.`} />
    : <div key="empty" className="trend empty"><span className="empty-mark">—</span>{empty}</div>;
}
