import { useCallback } from "react";

import { seconds } from "../core/contracts";
import { groupsOverTarget, parseGroups, rateLabel, type Group, type GroupSnapshot } from "../core/jobGroups";
import { readJson, usePolling } from "./data";

const groupsUrl = new URL("ci-job-groups.v1.json", document.baseURI).href;

async function readGroups(signal: AbortSignal): Promise<GroupSnapshot> {
  return parseGroups(await readJson(groupsUrl, signal));
}

function Row({ group }: { group: Group }) {
  const units = group.oversizedUnits.map((u) => `${u.unit} ${seconds(u.weightS)}`);
  const moved = group.disagreeingUnits.map((u) => `${u.unit} ${seconds(u.weightS)} → ${seconds(u.lastS)}`);
  return (
    <tr>
      <td>{group.group}</td>
      <td>{group.shards ?? "—"}</td>
      <td className={group.overCeiling ? "bad" : undefined} title={group.slowestJob ?? undefined}>{seconds(group.slowestS)} / {seconds(group.targetS)}{group.ceilingS > group.targetS ? ` · ${seconds(group.ceilingS)} ceiling` : ""}</td>
      <td>{seconds(group.setupS)} setup · {seconds(group.workS)} work</td>
      <td>{rateLabel(group.sccacheHitRate)} / {rateLabel(group.nxHitRate)}</td>
      <td title={units.join(", ")}>{group.oversizedUnits.length || "—"}</td>
      <td title={moved.join(", ")}>{group.disagreeingUnits.length || "—"}</td>
    </tr>
  );
}

/** Per group of jobs, the numbers of the newest run that ran it, from the `ci-job-groups.v1.json` the build writes from the shared CI database (`wf ci observatory`). */
export function JobGroupsPanel() {
  const read = useCallback(readGroups, []);
  const { value, unavailable } = usePolling(read, 600_000);
  const slow = value ? groupsOverTarget(value) : [];
  return (
    <section className="panel">
      <div className="panel-heading">
        <div><h2>Job group timing</h2><p>Slowest job of each group against its target, including setup. Red means it exceeded its ceiling.</p></div>
        <span className="counter">{value ? `run ${value.window.newestRun}` : "—"}</span>
      </div>
      {unavailable && !value ? <p className="table-empty">Job group data is not published for this build.</p> : null}
      {slow.length ? <p className="table-empty">Over the target: {slow.map((l) => l.group).join(", ")}.</p> : null}
      {value ? (
        <div className="table-scroll">
          <table className="table-compact">
            <thead><tr><th>Group</th><th>Jobs</th><th>Slowest job</th><th>Its setup / work</th><th>sccache / Nx hits</th><th>Oversized units</th><th>Weight moved</th></tr></thead>
            <tbody>{value.groups.map((group) => <Row key={group.group} group={group} />)}</tbody>
          </table>
        </div>
      ) : null}
    </section>
  );
}
