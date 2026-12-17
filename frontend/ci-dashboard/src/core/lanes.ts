export type LaneUnit = { unit: string; weightS: number; lastS?: number };

/** One lane of `wf ci observatory`'s `ci-lanes.v1.json`; the shard fields are null for a lane that only has unit rows. */
export type Lane = {
  lane: string;
  run: string | null;
  shards: number | null;
  slowestJob: string | null;
  slowestS: number | null;
  targetS: number;
  ceilingS: number;
  overTarget: boolean;
  overCeiling: boolean;
  setupS: number | null;
  workS: number | null;
  avgSetupS: number | null;
  avgWorkS: number | null;
  sccacheHitRate: number | null;
  nxHitRate: number | null;
  unitsRun: string | null;
  oversizedUnits: LaneUnit[];
  disagreeingUnits: LaneUnit[];
};

export type LaneSnapshot = {
  generatedAt: number;
  targetS: number;
  unitLimitS: number;
  window: { runs: number; newestRun: string; newestAt: number };
  cache: { run: string; sccacheHitRate: number | null; nxHitRate: number | null };
  lanes: Lane[];
};

const num = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? v : null);
const str = (v: unknown): string | null => (typeof v === "string" ? v : null);
const units = (v: unknown): LaneUnit[] =>
  (Array.isArray(v) ? v : []).map((u: Record<string, unknown>) => ({ unit: String(u.unit ?? ""), weightS: Number(u.weightS ?? 0), lastS: num(u.lastS) ?? undefined }));

export function parseLanes(raw: unknown): LaneSnapshot {
  const doc = raw as Record<string, any>;
  if (!doc || doc.ok !== true || doc.schema !== "ci-lanes/1" || !Array.isArray(doc.lanes)) throw new Error("ci-lanes.v1.json is not a ci-lanes/1 snapshot");
  const defaultTarget = num(doc.targetS) ?? 300;
  return {
    generatedAt: Number(doc.generatedAt ?? 0),
    targetS: defaultTarget,
    unitLimitS: Number(doc.unitLimitS ?? 150),
    window: { runs: Number(doc.window?.runs ?? 0), newestRun: String(doc.window?.newestRun ?? ""), newestAt: Number(doc.window?.newestAt ?? 0) },
    cache: { run: String(doc.cache?.run ?? ""), sccacheHitRate: num(doc.cache?.sccacheHitRate), nxHitRate: num(doc.cache?.nxHitRate) },
    lanes: doc.lanes.map((l: Record<string, unknown>): Lane => ({
      lane: String(l.lane ?? ""), run: str(l.run), shards: num(l.shards), slowestJob: str(l.slowestJob), slowestS: num(l.slowestS), overTarget: l.overTarget === true,
      targetS: num(l.targetS) ?? defaultTarget, ceilingS: num(l.ceilingS) ?? defaultTarget,
      overCeiling: typeof l.overCeiling === "boolean" ? l.overCeiling : l.overTarget === true,
      setupS: num(l.setupS), workS: num(l.workS), avgSetupS: num(l.avgSetupS), avgWorkS: num(l.avgWorkS), sccacheHitRate: num(l.sccacheHitRate), nxHitRate: num(l.nxHitRate),
      unitsRun: str(l.unitsRun), oversizedUnits: units(l.oversizedUnits), disagreeingUnits: units(l.disagreeingUnits),
    })),
  };
}

/** Lanes whose slowest shard job is over the target, longest first. */
export function lanesOverTarget(snapshot: LaneSnapshot): Lane[] {
  return snapshot.lanes.filter((l) => l.overTarget).sort((a, b) => (b.slowestS ?? 0) - (a.slowestS ?? 0));
}

export function rateLabel(rate: number | null): string {
  return rate == null ? "—" : `${Math.round(rate * 100)}%`;
}
