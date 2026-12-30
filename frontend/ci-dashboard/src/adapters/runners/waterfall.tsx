import { seconds } from "../../core/contracts";
import { formatValue, PHASES, phaseColor, type Cell, type RunnersDetail, type Waterfall, type WaterfallRow } from "../../core/runners";

export const LEVEL_COLORS = { idle: "#343b4b", busy: "#7d879c", saturated: "#ff6a4d", none: "transparent" } as const;

export function stepLabel(step: string): string {
  return step.replace(/@[0-9a-f]{40}\b/g, "").replace(/^Run \.\/\.github\/actions\//, "").replace(/^Run /, "").trim();
}

/** The CPU strip as one hard-stop gradient instead of a node per sample. */
function strip(cells: Cell[]): string {
  if (!cells.length) return "none";
  const stops = cells.flatMap((c) => [`transparent ${c.left}%`, `${LEVEL_COLORS[c.level]} ${c.left}%`, `${LEVEL_COLORS[c.level]} ${c.left + c.width}%`, `transparent ${c.left + c.width}%`]);
  return `linear-gradient(to right, ${stops.join(", ")})`;
}

// a runner that ended where it started has a zero-wide bar, and its segments no share of it
const share = (part: number, whole: number) => (whole > 0 ? (part / whole) * 100 : 0);

export function Legend({ thresholds }: { thresholds: RunnersDetail["thresholds"] }) {
  return (
    <div className="wf-legend">
      {PHASES.map((p) => <span key={p.id}><i style={{ background: p.color }} />{p.label}</span>)}
      <span className="wf-legend-sep" />
      <span><i className="thin" style={{ background: LEVEL_COLORS.idle }} />CPU &lt; {thresholds.idleCpuPct}%</span>
      <span><i className="thin" style={{ background: LEVEL_COLORS.busy }} />busy</span>
      <span><i className="thin" style={{ background: LEVEL_COLORS.saturated }} />&gt; {thresholds.saturatedCpuPct}% or PSI &gt; {thresholds.saturatedPsiPct}%</span>
    </div>
  );
}

function GroupHeader({ row }: { row: Extract<WaterfallRow, { kind: "group" }> }) {
  const facts = [
    `${row.runners} runner${row.runners === 1 ? "" : "s"}`,
    `slowest ${seconds(row.slowestS)}`,
    ...(row.previousSlowestS == null ? [] : [`previous slowest ${seconds(row.previousSlowestS)}`]),
    ...(row.targetS == null ? [] : [`target ${formatValue(row.targetS, "s")}`]),
    ...(row.ceilingS == null ? [] : [`ceiling ${formatValue(row.ceilingS, "s")}`]),
  ];
  return (
    <div className="wf-group">
      <span className="wf-label"><strong>{row.group}</strong> <small>{facts.join(" · ")}</small></span>
    </div>
  );
}

export function RunnerWaterfall({ layout, selected, onSelect }: { layout: Waterfall; selected: string | null; onSelect: (job: string) => void }) {
  return (
    <div className="wf" role="group" aria-label="Runner waterfall">
      <div className="wf-head">
        <span className="wf-label">Runner</span>
        <div className="wf-track wf-ticks" aria-hidden>
          {layout.ticks.map((t) => <span key={t.s} style={{ left: `${t.pct}%` }}>{t.label}</span>)}
        </div>
      </div>
      <div className="wf-body">
        <div className="wf-grid" aria-hidden>
          {layout.ticks.map((t) => <i key={t.s} style={{ left: `${t.pct}%` }} />)}
        </div>
        {layout.rows.map((row) => row.kind === "group" ? <GroupHeader key={`group-${row.group}`} row={row} /> : (
          <button
            type="button"
            key={row.runner.job}
            className={`wf-row${row.runner.job === selected ? " active" : ""}${row.runner.conclusion === "failure" ? " failed" : ""}`}
            onClick={() => onSelect(row.runner.job)}
            aria-pressed={row.runner.job === selected}
            aria-label={`${row.runner.job}, ${seconds(row.runner.secs)}`}
          >
            <span className="wf-label">
              <span className="wf-name">{row.runner.shard != null ? `${row.runner.shard}/${row.runner.of}` : row.runner.job}</span>
              <span className="wf-secs">{seconds(row.runner.secs)}</span>
            </span>
            <span className="wf-track">
              <span className="wf-bar" style={{ left: `${row.left}%`, width: `${Math.max(0, row.width)}%` }}>
                {row.segments.map((s, i) => (
                  <i
                    key={`${i}-${s.name}`}
                    title={`${stepLabel(s.name)} · ${seconds(s.secs)}`}
                    style={{ left: `${share(s.left - row.left, row.width)}%`, width: `${share(s.width, row.width)}%`, background: phaseColor(s.phase) }}
                  />
                ))}
              </span>
              <span className="wf-cpu" style={{ backgroundImage: strip(row.cells) }} />
            </span>
          </button>
        ))}
      </div>
    </div>
  );
}
