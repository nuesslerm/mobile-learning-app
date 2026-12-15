import type { Tone } from "../../core/series";

export const colors = {
  bg: "#0b0b0d",
  card: "#121214",
  line: "#1f1f23",
  muted: "#8a8a92",
  text: "#e8e8ec",
  good: "#22c55e",
  warn: "#eab308",
  bad: "#ef4444",
  info: "#38bdf8",
} as const;

export const toneColor = (tone: Tone) => colors[tone];
