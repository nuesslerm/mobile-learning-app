import { createColumnHelper, flexRender, getCoreRowModel, getSortedRowModel, useReactTable, type SortingState } from "@tanstack/react-table";
import { ArrowDown, ArrowUp } from "lucide-react";
import { useMemo, useState } from "react";

import { seconds } from "../../core/contracts";
import { runnerSplit, type Runner } from "../../core/runners";

type Row = Runner & { setupS: number; testS: number; otherS: number };
type Nullable = "cpuAvg" | "cpuP95" | "idleS" | "saturatedS" | "memPeakMb" | "iowaitAvg" | "load1Max";
const column = createColumnHelper<Row>();
const optional = (key: Nullable, header: string, format: (v: number) => string) =>
  column.accessor((r) => r[key] ?? undefined, { id: key, header, sortUndefined: "last", cell: ({ getValue }) => { const v = getValue(); return v == null ? "—" : format(v); } });

const columns = [
  column.accessor("job", { header: "Job", cell: ({ getValue }) => <strong>{getValue()}</strong> }),
  column.accessor("lane", { header: "Lane" }),
  column.accessor("secs", { header: "Secs", cell: ({ getValue }) => seconds(getValue()) }),
  column.accessor("setupS", { header: "Setup", cell: ({ getValue }) => seconds(getValue()) }),
  column.accessor("testS", { header: "Tests", cell: ({ getValue }) => seconds(getValue()) }),
  optional("cpuAvg", "CPU avg", (v) => `${Math.round(v)}%`),
  optional("cpuP95", "CPU p95", (v) => `${Math.round(v)}%`),
  optional("idleS", "Idle", seconds),
  optional("saturatedS", "Saturated", seconds),
  optional("memPeakMb", "Mem peak", (v) => `${Math.round(v).toLocaleString("en")} MB`),
  optional("iowaitAvg", "iowait", (v) => `${v.toFixed(1)}%`),
  optional("load1Max", "Load max", (v) => v.toFixed(2)),
  column.accessor((r) => r.units.length, { id: "units", header: "Units" }),
];

export function RunnersTable({ runners, lanes, selected, onSelect }: { runners: Runner[]; lanes: string[]; selected: string | null; onSelect: (job: string) => void }) {
  const [text, setText] = useState("");
  const [lane, setLane] = useState<string | null>(null);
  const [sorting, setSorting] = useState<SortingState>([{ id: "secs", desc: true }]);
  const data = useMemo(() => {
    const needle = text.trim().toLowerCase();
    return runners
      .filter((r) => (!lane || r.lane === lane) && (!needle || `${r.job} ${r.lane} ${r.runner}`.toLowerCase().includes(needle)))
      .map((r): Row => ({ ...r, ...runnerSplit(r) }));
  }, [runners, text, lane]);
  const table = useReactTable({ data, columns, state: { sorting }, onSortingChange: setSorting, getCoreRowModel: getCoreRowModel(), getSortedRowModel: getSortedRowModel() });
  return (
    <section className="panel" aria-label="Every runner">
      <div className="panel-heading">
        <div><h2>Every runner</h2><p>Click a row to inspect that runner above. Setup counts install; tests counts only the test steps.</p></div>
        <input className="filter-box" type="search" placeholder="Filter jobs" aria-label="Filter jobs" value={text} onChange={(e) => setText(e.target.value)} />
      </div>
      <div className="pill-row" role="group" aria-label="Lanes">
        <button type="button" className={lane == null ? "pill active" : "pill"} aria-pressed={lane == null} onClick={() => setLane(null)}>All {runners.length}</button>
        {lanes.map((l) => (
          <button key={l} type="button" className={lane === l ? "pill active" : "pill"} aria-pressed={lane === l} onClick={() => setLane(lane === l ? null : l)}>
            {l} {runners.filter((r) => r.lane === l).length}
          </button>
        ))}
      </div>
      <div className="table-scroll">
        <table className="table-compact runners-table">
          <thead>
            {table.getHeaderGroups().map((group) => (
              <tr key={group.id}>
                {group.headers.map((header) => {
                  const sort = header.column.getIsSorted();
                  return (
                    <th key={header.id} aria-sort={sort === "asc" ? "ascending" : sort === "desc" ? "descending" : "none"}>
                      <button type="button" onClick={header.column.getToggleSortingHandler()}>
                        {flexRender(header.column.columnDef.header, header.getContext())}
                        {sort === "asc" ? <ArrowUp size={12} /> : sort === "desc" ? <ArrowDown size={12} /> : null}
                      </button>
                    </th>
                  );
                })}
              </tr>
            ))}
          </thead>
          <tbody>
            {table.getRowModel().rows.map((row) => (
              <tr
                key={row.id}
                className={`clickable-row${row.original.job === selected ? " row-active" : ""}${row.original.conclusion === "failure" ? " row-failed" : ""}`}
                tabIndex={0}
                onClick={() => onSelect(row.original.job)}
                onKeyDown={(e) => { if (e.key === "Enter") onSelect(row.original.job); }}
              >
                {row.getVisibleCells().map((cell) => <td key={cell.id}>{flexRender(cell.column.columnDef.cell, cell.getContext())}</td>)}
              </tr>
            ))}
          </tbody>
        </table>
        {!data.length && <p className="table-empty">No runner matches this filter.</p>}
      </div>
    </section>
  );
}
