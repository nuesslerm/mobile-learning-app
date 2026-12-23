import { useCallback } from "react";

import { seconds } from "../core/contracts";
import { lanesOverTarget, parseLanes, rateLabel, type Lane, type LaneSnapshot } from "../core/lanes";
import { readJson, usePolling } from "./data";

const lanesUrl = new URL("ci-lanes.v1.json", document.baseURI).href;

async function readLanes(signal: AbortSignal): Promise<LaneSnapshot> {
  return parseLanes(await readJson(lanesUrl, signal));
}

function Row({ lane }: { lane: Lane }) {
  const units = lane.oversizedUnits.map((u) => `${u.unit} ${seconds(u.weightS)}`);
  const moved = lane.disagreeingUnits.map((u) => `${u.unit} ${seconds(u.weightS)} → ${seconds(u.lastS)}`);
  return (
    <tr>
      <td>{lane.lane}</td>
      <td>{lane.shards ?? "—"}</td>
      <td className={lane.overCeiling ? "bad" : undefined} title={lane.slowestJob ?? undefined}>{seconds(lane.slowestS)} / {seconds(lane.targetS)}{lane.ceilingS > lane.targetS ? ` · ${seconds(lane.ceilingS)} ceiling` : ""}</td>
      <td>{seconds(lane.setupS)} setup · {seconds(lane.workS)} work</td>
      <td>{rateLabel(lane.sccacheHitRate)} / {rateLabel(lane.nxHitRate)}</td>
      <td title={units.join(", ")}>{lane.oversizedUnits.length || "—"}</td>
      <td title={moved.join(", ")}>{lane.disagreeingUnits.length || "—"}</td>
    </tr>
  );
}

/** Per lane, the numbers of the newest run that ran it, from the `ci-lanes.v1.json` the build writes from the shared CI database (`wf ci observatory`). */
export function LanesPanel() {
  const read = useCallback(readLanes, []);
  const { value, unavailable } = usePolling(read, 600_000);
  const slow = value ? lanesOverTarget(value) : [];
  return (
    <section className="panel">
      <div className="panel-heading">
        <div><h2>Lane timing budgets</h2><p>Slowest shard against its target, including setup. Red means it exceeded its ceiling.</p></div>
        <span className="counter">{value ? `run ${value.window.newestRun}` : "—"}</span>
      </div>
      {unavailable && !value ? <p className="table-empty">Lane data is not published for this build.</p> : null}
      {slow.length ? <p className="table-empty">Over the target: {slow.map((l) => l.lane).join(", ")}.</p> : null}
      {value ? (
        <div className="table-scroll">
          <table className="table-compact">
            <thead><tr><th>Lane</th><th>Shards</th><th>Slowest shard</th><th>Its setup / work</th><th>sccache / Nx hits</th><th>Oversized units</th><th>Weight moved</th></tr></thead>
            <tbody>{value.lanes.map((lane) => <Row key={lane.lane} lane={lane} />)}</tbody>
          </table>
        </div>
      ) : null}
    </section>
  );
}
