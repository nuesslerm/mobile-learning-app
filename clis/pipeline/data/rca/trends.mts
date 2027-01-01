const $ = (id) => document.getElementById(id);
const recordings = JSON.parse($('data').textContent).sort(
  (a, b) => Date.parse(b.started) - Date.parse(a.started)
);
const archive = recordings.flatMap(observations);
const groups = new Map();
for (const r of archive) {
  r.metrics = metrics(r);
  const name = groupName(r);
  if (!groups.has(name)) groups.set(name, []);
  groups.get(name).push(r);
}
export const fmt = (ms) => (Number.isFinite(ms) ? (ms / 1000).toFixed(2) + ' s' : '—');
export const pct = (n) => (Number.isFinite(n) ? n.toFixed(1) + '%' : '—');
export const settle = 'RCA settled';
export function el(tag, parent, text, cls) {
  const node = document.createElement(tag);
  if (text != null) node.textContent = text;
  if (cls) node.className = cls;
  parent.append(node);
  return node;
}
function score(r) {
  const sample = r.sample;
  if (sample?.status === 'failed' || r.spans.some((s) => s.kind === 'settle' && s.failed))
    return { text: 'Incomplete', cls: 'bad' };
  if (sample?.passed === true) return { text: 'Passed', cls: 'good' };
  if (sample?.passed === false) return { text: 'Failed', cls: 'bad' };
  return { text: 'Unscored' };
}
export function why(r) {
  const s = r.sample;
  return (
    [
      s?.finding,
      s?.missing?.length && 'Missing ' + s.missing.join(', ') + '.',
      s?.checks?.total && s.checks.passed + '/' + s.checks.total + ' code checks passed.',
    ]
      .filter(Boolean)
      .join(' ') || (score(r).cls === 'bad' ? 'No reason recorded.' : '—')
  );
}
export const step = (s) => (s?.step === 1 ? 'Initial' : s?.step === 2 ? 'Follow-up' : '—');
