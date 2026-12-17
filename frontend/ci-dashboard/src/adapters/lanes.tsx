import { useCallback } from "react";

import { seconds } from "../core/contracts";
import { lanesOverTarget, parseLanes, rateLabel, type Lane, type LaneSnapshot } from "../core/lanes";
import { usePolling } from "./data";

const lanesUrl = new URL("ci-lanes.v1.json", document.baseURI).href;

async function readLanes(signal: AbortSignal): Promise<LaneSnapshot> {
  const response = await fetch(lanesUrl, { signal, cache: "no-cache" });
  if (!response.ok) throw new Error(`Request failed (${response.status})`);
  return parseLanes(await response.json());
}

function Row({ lane, targetS }: { lane: Lane; targetS: number }) {
  const units = [...lane.oversizedUnits.map((u) => `${u.unit} ${seconds(u.weightS)}`)];
  const moved = lane.disagreeingUnits.map((u) => `${u.unit} ${seconds(u.weightS)} → ${seconds(u.lastS)}`);
  return (
    <tr>
      <td>{lane.lane}</td>
      <td>{lane.shards ?? "—"}</td>
      <td className={lane.overTarget ? "bad" : undefined} title={lane.slowestJob ?? undefined}>{seconds(lane.slowestS)} / {seconds(targetS)}</td>
      <td>{seconds(lane.setupS)} setup · {seconds(lane.workS)} work</td>
      <td>{rateLabel(lane.sccacheHitRate)} / {rateLabel(lane.nxHitRate)}</td>
      <td title={units.join(", ")}>{lane.oversizedUnits.length || "—"}</td>
      <td title={moved.join(", ")}>{lane.disagreeingUnits.length || "—"}</td>
    </tr>
  );
}

/** Per lane, the numbers of the newest run that ran it, from the `ci-lanes.v1.json` the build writes from Postgres (`wf ci observatory`). */
export function LanesPanel() {
  const read = useCallback(readLanes, []);
  const { value, unavailable } = usePolling(read, 600_000);
  const slow = value ? lanesOverTarget(value) : [];
  return (
    <section className="panel">
      <div className="panel-heading">
        <div><h2>Lanes against the {value ? seconds(value.targetS) : "5m"} target</h2><p>Shard count, slowest shard job, setup against work seconds of that job, sccache and Nx hit rates, units over {value ? seconds(value.unitLimitS) : "150s"} and units whose weight moved from their last run</p></div>
        <span className="counter">{value ? `run ${value.window.newestRun}` : "—"}</span>
      </div>
      {unavailable && !value ? <p className="table-empty">Lane data is not published for this build.</p> : null}
      {slow.length ? <p className="table-empty">Over the target: {slow.map((l) => l.lane).join(", ")}.</p> : null}
      {value ? (
        <div className="table-scroll">
          <table className="table-compact">
            <thead><tr><th>Lane</th><th>Shards</th><th>Slowest shard</th><th>Its setup / work</th><th>sccache / Nx hits</th><th>Oversized units</th><th>Weight moved</th></tr></thead>
            <tbody>{value.lanes.map((lane) => <Row key={lane.lane} lane={lane} targetS={value.targetS} />)}</tbody>
          </table>
        </div>
      ) : null}
    </section>
  );
}
