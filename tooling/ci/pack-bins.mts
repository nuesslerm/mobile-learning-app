// Keep the runtime packing in sync with ci_nx_layout.rs.
import { readFileSync } from 'node:fs';

type SourceTask = { id: string; cost_s: number; deps: number[] };
type Unit = { tasks: number[]; cost: number };
type Bin = { units: number[]; work: number };

const [file, affectedArg, capArg, setupArg] = process.argv.slice(2);
const all: SourceTask[] = JSON.parse(readFileSync(file, 'utf8'));
const affected = affectedArg === 'all' ? null : new Set(affectedArg.split(',').filter(Boolean));
const cap = Number(capArg);
const setup = Number(setupArg);
const split = (id: string): [string, string] => {
  const at = id.indexOf(':');
  return at < 0 ? [id, ''] : [id.slice(0, at), id.slice(at + 1)];
};

const targets = [...new Set(all.map((t) => split(t.id)[1]))].sort();
const keep = all.map((t, i) => i).filter((i) => affected === null || affected.has(split(all[i].id)[0]));
const at = new Map(keep.map((old, now) => [old, now]));
const tasks = keep.map((old) => ({ id: all[old].id, cost: all[old].cost_s, deps: all[old].deps.flatMap((dependency) => {
  const retained = at.get(dependency);
  return retained === undefined ? [] : [retained];
}) }));

const units = () => {
  const parent = tasks.map((_, i) => i);
  const root = (i: number) => {
    let r = i;
    while (parent[r] !== r) r = parent[r];
    for (let n = i; parent[n] !== r; ) [n, parent[n]] = [parent[n], r];
    return r;
  };
  tasks.forEach((t, i) =>
    t.deps.forEach((d) => {
      const [a, b] = [root(i), root(d)];
      if (a !== b) parent[Math.max(a, b)] = Math.min(a, b);
    }),
  );
  const byRoot = new Map<number, number[]>();
  tasks.forEach((_, i) => {
    const r = root(i);
    byRoot.set(r, [...(byRoot.get(r) ?? []), i]);
  });
  return [...byRoot.entries()].sort(([a], [b]) => a - b).map(([, members]) => ({
    tasks: members,
    cost: members.reduce((sum, member) => sum + tasks[member].cost, 0),
  }));
};

const pack = (us: Unit[], k: number) => {
  const order = us.map((_, i) => i).sort((a, b) => us[b].cost - us[a].cost || a - b);
  const bins: Bin[] = Array.from({ length: Math.max(k, 1) }, () => ({ units: [], work: 0 }));
  for (const u of order) {
    let lightest = 0;
    bins.forEach((b, i) => {
      if (b.work < bins[lightest].work) lightest = i;
    });
    bins[lightest].units.push(u);
    bins[lightest].work += us[u].cost;
  }
  return bins.filter((b) => b.units.length > 0).sort((a, b) => b.work - a.work);
};

const label = (members: number[]) => {
  const ts = [...new Set(members.map((m) => split(tasks[m].id)[1]))].sort();
  const ps = [...new Set(members.map((m) => split(tasks[m].id)[0]))].sort();
  const commands = ts.slice(0, 4);
  const tail = ts.length > commands.length ? ` +${ts.length - commands.length}` : '';
  const shown = ps.slice(0, 3);
  const more = ps.length - shown.length;
  return `${commands.join(', ')}${tail} · ${shown.join(', ')}${more > 0 ? ` +${more}` : ''}`;
};

const us = units();
let best: { finish: number; bins: Bin[] } | null = null;
for (let k = 1; k <= Math.min(cap, Math.max(us.length, 1)); k++) {
  const bins = pack(us, k);
  const finish = setup + (bins[0]?.work ?? 0);
  if (best === null || finish < best.finish - 1e-9) best = { finish, bins };
}
const out = (best?.bins ?? []).map((bin, i) => {
  const members = bin.units.flatMap((u) => us[u].tasks);
  const t: Record<string, string[]> = Object.fromEntries(targets.map((target) => [target, []]));
  for (const m of members) {
    const [project, target] = split(tasks[m].id);
    t[target].push(project);
  }
  return { i: i + 1, label: label(members), t: Object.fromEntries(Object.entries(t).map(([k, v]) => [k, [...new Set(v)].sort().join(',')])) };
});
process.stdout.write(JSON.stringify(out));
