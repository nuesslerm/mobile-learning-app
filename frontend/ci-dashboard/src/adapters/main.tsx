import type { PublicClientApplication } from "@azure/msal-browser";
import * as ToggleGroup from "@radix-ui/react-toggle-group";
import { createColumnHelper, flexRender, getCoreRowModel, getSortedRowModel, useReactTable } from "@tanstack/react-table";
import { Activity, ArrowDown, ArrowDownToLine, ArrowUp, ArrowUpRight, CheckCircle2, Clock3, Gauge, GitBranch, Layers3, Orbit, Sparkles } from "lucide-react";
import { motion, MotionConfig } from "motion/react";
import { StrictMode, useCallback, useMemo, useState } from "react";
import { createRoot } from "react-dom/client";
import { createHashRouter, Link, RouterProvider, useParams } from "react-router";
import { Trend } from "./chart";
import { preview, readJobs, readRuns, readSnapshot, repository, shortDate, shortTime, snapshotUrl, usePolling } from "./data";
import { seconds, type Run, type Timing } from "../core/contracts";
import "./style.css";

const emptyRuns: Run[] = [];
const activityDuration = (run: Run) => (Date.parse(run.updated_at) - Date.parse(run.created_at)) / 1000;
const percent = (ratio: number) => `${Math.round(ratio * 100)}%`;
const runTitle = (run: Run) => run.name.replaceAll("_", " ").split("+", 1)[0];
const priority = (run: Run) => run.status !== "completed" ? 0 : run.conclusion === "failure" ? 1 : 2;

function Status({ item }: { item: Pick<Run, "status" | "conclusion"> }) {
  const value = item.conclusion ?? item.status;
  return <span className={`status status-${value}`}><i />{value.replaceAll("_", " ")}</span>;
}

const column = createColumnHelper<{ run: Run; timing?: Timing }>();
const columns = [
  column.accessor(({ run }) => runTitle(run), {
    id: "workflow", header: "Workflow",
    cell: ({ row, getValue }) => <Link className="run-link" to={`/run/${row.original.run.id}`}>{getValue()} <ArrowUpRight size={13} /></Link>,
  }),
  column.accessor(({ run }) => run.conclusion ?? run.status, {
    id: "status", header: "Status", cell: ({ row }) => <Status item={row.original.run} />,
  }),
  column.accessor(({ run }) => run.head_sha.slice(0, 7), { id: "commit", header: "Commit", cell: ({ getValue }) => <code>{getValue()}</code> }),
  column.accessor(({ run, timing }) => run.status === "completed" ? timing?.wallSeconds ?? activityDuration(run) : undefined, {
    id: "duration", header: "Duration", cell: ({ getValue }) => seconds(getValue()),
  }),
  column.accessor(({ run }) => Date.parse(run.created_at), {
    id: "started", header: "Started", cell: ({ getValue }) => `${shortDate.format(getValue())} · ${shortTime.format(getValue())}`,
  }),
];

function RunsTable({ runs, timings }: { runs: Run[]; timings: Map<string, Timing> }) {
  const data = useMemo(() => runs.map((run) => ({ run, timing: timings.get(String(run.id)) })), [runs, timings]);
  const table = useReactTable({ data, columns, getCoreRowModel: getCoreRowModel(), getSortedRowModel: getSortedRowModel() });
  return <div className="table-scroll"><table>
    <thead>{table.getHeaderGroups().map((group) => <tr key={group.id}>{group.headers.map((header) => {
      const sort = header.column.getIsSorted();
      return <th key={header.id} aria-sort={sort === "asc" ? "ascending" : sort === "desc" ? "descending" : "none"}>
        <button onClick={header.column.getToggleSortingHandler()}>{flexRender(header.column.columnDef.header, header.getContext())} {sort === "asc" ? <ArrowUp size={12} /> : sort === "desc" ? <ArrowDown size={12} /> : null}</button>
      </th>;
    })}</tr>)}</thead>
    <tbody>{table.getRowModel().rows.slice(0, 12).map((row) => <tr key={row.id}>{row.getVisibleCells().map((cell) => <td key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</td>)}</tr>)}</tbody>
  </table>{!runs.length && <p className="table-empty">Workflow activity will appear here.</p>}</div>;
}

function RunDetails({ runs }: { runs: Run[] }) {
  const { id = "" } = useParams();
  const read = useCallback((signal: AbortSignal) => readJobs(id, signal), [id]);
  const { value, unavailable } = usePolling(read, 180_000);
  const run = runs.find((entry) => String(entry.id) === id);
  const jobs = value?.jobs ?? [];
  return <section className="panel" id="run-detail">
    <div className="panel-heading"><div><h2>{run ? runTitle(run) : `Run ${id}`}</h2><p>{jobs.length} jobs</p></div>
      <a className="button" href={`https://github.com/${repository}/actions/runs/${id}`}>Open in GitHub <ArrowUpRight size={15} /></a>
    </div>
    {unavailable && <p className="notice">Job status is temporarily unavailable.</p>}
    {!!jobs.length && <ul className="jobs">{jobs.map((job) => <li key={job.id}><a href={job.html_url}>{job.name}</a><Status item={job} />
      <span>{job.completed_at && job.started_at ? seconds((Date.parse(job.completed_at) - Date.parse(job.started_at)) / 1000) : "—"}</span></li>)}</ul>}
  </section>;
}

type NativeLane = "ios-simulator" | "redroid";
type Skin = "tamagui" | "orca";
type Interaction = "open" | "reveal";
const nativeLabels = {
  "ios-simulator": { name: "iOS Simulator", metric: "ios.captureGapP95Ms", title: "Capture gap p95" },
  redroid: { name: "Android redroid", metric: "android.frameP95Ms", title: "Frame time p95" },
} as const;

function Tabs<T extends string>({ label, value, options, onChange }: { label: string; value: T; options: [T, string][]; onChange: (value: T) => void }) {
  return <ToggleGroup.Root className="tabs" type="single" aria-label={label} value={value}
    onValueChange={(next) => {
      const selected = options.find(([key]) => key === next);
      if (selected) onChange(selected[0]);
    }}>
    {options.map(([key, text]) => <ToggleGroup.Item key={key} value={key}>{text}</ToggleGroup.Item>)}
  </ToggleGroup.Root>;
}

function Dashboard() {
  const [period, setPeriod] = useState("30");
  const [lane, setLane] = useState<NativeLane>("ios-simulator");
  const [skin, setSkin] = useState<Skin>("tamagui");
  const [interaction, setInteraction] = useState<Interaction>("reveal");
  const { id, sha } = useParams();
  const runPoll = usePolling(readRuns, 100_000);
  const { value: snapshot, unavailable: snapshotUnavailable } = usePolling(readSnapshot, 80_000);
  const allRuns = runPoll.value?.workflow_runs ?? emptyRuns;
  const anchor = Math.max(...allRuns.map((run) => Date.parse(run.created_at)), ...snapshot?.frames.map((frame) => Date.parse(frame.recordedAt)) ?? [0]);
  const since = anchor - Number(period) * 86_400_000;
  const runs = useMemo(() => allRuns.filter((run) => Date.parse(run.created_at) >= since && run.conclusion !== "skipped"), [allRuns, since]);
  const completed = runs.filter((run) => run.conclusion === "success" || run.conclusion === "failure");
  const successful = completed.filter((run) => run.conclusion === "success").length;
  const active = runs.filter((run) => run.status !== "completed").length;
  const timings = useMemo(() => new Map(snapshot?.runs.map((run) => [run.runId, run])), [snapshot]);
  const chartRun = completed.find((run) => run.name.startsWith("mobile_build"));
  const workflow = chartRun ? completed.filter((run) => run.name === chartRun.name) : completed;
  const byRun = new Map<string, [number, number]>();
  for (const point of snapshot?.runs ?? []) {
    const time = Date.parse(point.recordedAt ?? "");
    if (point.workflow === "mobile-build" && time >= since && point.wallSeconds != null) {
      byRun.set(point.runId, [time, point.wallSeconds / 60]);
    }
  }
  for (const run of workflow) {
    if (byRun.has(String(run.id)) || (chartRun == null && byRun.size && !run.name.startsWith("mobile_build"))) continue;
    byRun.set(String(run.id), [Date.parse(run.created_at), (timings.get(String(run.id))?.wallSeconds ?? activityDuration(run)) / 60]);
  }
  const durations = [...byRun.values()].sort(([a], [b]) => a - b);
  const native = nativeLabels[lane];
  const frames = snapshot?.frames.filter((point) => point.lane === lane && point.metric === native.metric && Date.parse(point.recordedAt) >= since) ?? [];
  const version = frames[0]?.journeyVersion;
  const framePoints: [number, number][] = frames.filter((point) => point.journeyVersion === version).map<[number, number]>((point) => [Date.parse(point.recordedAt), point.value]).sort(([a], [b]) => a - b);
  const measurements = snapshot?.react.filter((point) => point.skin === skin && Date.parse(point.recordedAt) >= since) ?? [];
  const commitPoints = measurements.filter((point) => point.interaction === interaction)
    .map<[number, number]>((point) => [Date.parse(point.recordedAt), point.commits]).sort(([a], [b]) => a - b);
  const last = runs.find((run) => run.status === "completed");
  const activityRuns = useMemo(() => runs.filter((run) => !sha || run.head_sha === sha).sort((a, b) => priority(a) - priority(b)), [runs, sha]);
  const stats = [
    { icon: Activity, label: "Active workflows", value: runs.length ? String(active) : "—", meta: "Queued and in progress", color: "mint" },
    { icon: CheckCircle2, label: "Success rate", value: completed.length ? percent(successful / completed.length) : "—", meta: `${successful} successful · ${completed.length} finished`, color: "lilac" },
    { icon: Clock3, label: "Latest workflow", value: seconds(last ? timings.get(String(last.id))?.wallSeconds ?? activityDuration(last) : null), meta: last ? runTitle(last) : "Awaiting workflow history", color: "amber" },
    { icon: Gauge, label: "Latest frame sample", value: framePoints.length ? `${framePoints.at(-1)?.[1].toFixed(1)} ms` : "—", meta: `${native.name} · ${native.title}`, color: "rose" },
  ];
  return <MotionConfig reducedMotion="user">
    <header className="top"><div className="top-inner">
      <Link to="/" className="brand"><span className="logo"><Orbit size={21} /></span><span>CI Observatory</span></Link>
      <div className="top-actions"><span className="live"><i />{preview ? "Recorded preview" : runPoll.unavailable ? "Refresh delayed" : "Auto-refresh"}</span>
        <a href={snapshotUrl} className="icon-link" aria-label="Download metrics JSON" title="Download metrics JSON"><ArrowDownToLine size={17} /></a>
        <a href={`https://github.com/${repository}/actions`} className="button top-github">GitHub Actions <ArrowUpRight size={14} /></a></div>
    </div></header>
    <main>
      <motion.section className="intro" initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.4 }}>
        <div><p className="eyebrow"><GitBranch size={14} /> MOBILE LEARNING APP <span>/</span> DEV</p><h1>Performance overview</h1>
          <p>Workflow health and Tamil Review benchmarks.</p></div>
        <Tabs label="Date range" value={period} options={[["7", "7 days"], ["14", "14 days"], ["30", "30 days"]]} onChange={setPeriod} />
      </motion.section>
      {(snapshotUnavailable || runPoll.unavailable) && <p className="notice">Some sources are delayed. Available measurements are still shown.</p>}
      <section className="stats" aria-label="Key metrics">{stats.map(({ icon: Icon, label, value, meta, color }, index) =>
        <motion.article className="stat" key={label} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.35, delay: index * 0.045 }}>
          <div className={`stat-icon ${color}`}><Icon size={17} /></div><p>{label}</p><strong>{value}</strong><small>{meta}</small>
        </motion.article>)}</section>
      <div className="charts">
        <section className="panel"><div className="panel-heading"><div><h2>Workflow duration</h2><p>{chartRun ? "Mobile build · completed runs" : "Completed runs"}</p></div><span className="chart-label mint"><i /> Wall time</span></div>
          <Trend points={durations} color="#6ee7c0" unit="min" label="Wall time" empty="Awaiting completed workflow runs." />
        </section>
        <section className="panel"><div className="panel-heading"><div><h2>Native frames</h2><p>Tamil Review · {native.title}{version ? ` · v${version}` : ""}</p></div>
          <Tabs<NativeLane> label="Native platform" value={lane} options={[["ios-simulator", "iOS"], ["redroid", "Redroid"]]} onChange={setLane} /></div>
          <Trend points={framePoints} color="#b4a1ff" unit="ms" label={native.title} empty={`Awaiting ${native.name} measurements.`} />
        </section>
      </div>
      {id && /^\d+$/.test(id) && <RunDetails key={id} runs={allRuns} />}
      <section className="panel activity"><div className="panel-heading"><div><h2>Workflow activity</h2><p>{sha ? <>Commit <code>{sha.slice(0, 7)}</code> · <Link to="/">All commits</Link></> : "Select a workflow to see its jobs."}</p></div><span className="counter">{activityRuns.length} workflows</span></div>
        <RunsTable runs={activityRuns} timings={timings} />
      </section>
      <div className="charts secondary">
        <section className="panel"><div className="panel-heading"><div><h2><Layers3 size={17} /> Screen commits</h2><p>Tamil Review · React flow benchmark</p></div>
          <Tabs<Skin> label="React skin" value={skin} options={[["tamagui", "Tamagui"], ["orca", "Orca"]]} onChange={setSkin} /></div>
          <div className="commit-list">{(["open", "reveal"] as const).map((item) => {
            const point = measurements.find((measurement) => measurement.interaction === item);
            return <button key={item} aria-pressed={item === interaction} onClick={() => setInteraction(item)}><span>{item === "open" ? "Open Review" : "Tap Reveal"}</span><strong>{point?.commits ?? "—"}</strong></button>;
          })}</div>
          <Trend points={commitPoints} color="#6ee7c0" unit="" label={interaction === "open" ? "Open Review commits" : "Reveal commits"} empty={`Awaiting ${skin === "orca" ? "Orca" : "Tamagui"} measurements.`} />
        </section>
        <section className="panel"><div className="panel-heading"><div><h2><Sparkles size={17} /> Optimization suggestions</h2><p>Evidence from completed workflows</p></div></div>
          {snapshot?.suggestions.length ? <ul className="suggestions">{snapshot.suggestions.map((suggestion) => <li key={suggestion.runId}>{suggestion.text} <Link to={`/run/${suggestion.runId}`}>Current run</Link> · <Link to={`/run/${suggestion.baselineRunId}`}>Baseline</Link></li>)}</ul> : <p className="table-empty">No suggestions have been published.</p>}
        </section>
      </div>
      <footer><span>CI Observatory</span><a href={snapshotUrl}>Metrics JSON v1 <ArrowUpRight size={13} /></a></footer>
    </main>
  </MotionConfig>;
}

const router = createHashRouter([
  { path: "/", Component: Dashboard },
  { path: "/run/:id", Component: Dashboard },
  { path: "/commit/:sha", Component: Dashboard },
]);

function SignIn({ client }: { client?: PublicClientApplication }) {
  const [error, setError] = useState(false);
  return <main className="signin"><section className="panel">
    <span className="logo"><Orbit size={23} /></span><h1>CI Observatory</h1><p>Sign in with Microsoft to open the dashboard.</p>
    {client ? <button className="button" onClick={() => {
      setError(false);
      void client.loginRedirect({ scopes: ["openid", "profile"] }).catch(() => setError(true));
    }}>Sign in with Microsoft <ArrowUpRight size={15} /></button> : <p className="notice">Microsoft sign-in has not been configured.</p>}
    {error && <p className="notice" role="alert">Sign-in could not start. Try again.</p>}
  </section></main>;
}

async function start() {
  const root = createRoot(document.getElementById("root")!);
  const showDashboard = () => root.render(<StrictMode><RouterProvider router={router} /></StrictMode>);
  if (preview) {
    showDashboard();
    return;
  }
  const clientId = import.meta.env.VITE_CI_DASHBOARD_ENTRA_CLIENT_ID;
  const tenantId = import.meta.env.VITE_CI_DASHBOARD_ENTRA_TENANT_ID;
  if (!clientId || !tenantId) {
    root.render(<SignIn />);
    return;
  }
  const { PublicClientApplication } = await import("@azure/msal-browser");
  const client = new PublicClientApplication({
    auth: { clientId, authority: `https://login.microsoftonline.com/${tenantId}`, redirectUri: new URL("./", document.baseURI).href },
    cache: { cacheLocation: "sessionStorage" },
  });
  try {
    await client.initialize();
    await client.handleRedirectPromise();
    if (client.getAllAccounts().length) showDashboard();
    else root.render(<SignIn client={client} />);
  } catch {
    root.render(<SignIn client={client} />);
  }
}

void start();
