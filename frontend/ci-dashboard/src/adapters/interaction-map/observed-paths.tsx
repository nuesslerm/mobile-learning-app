import { tracedFetch } from '@lib/tracing';
import { ArrowLeft, ArrowRight } from 'lucide-react';
import { Suspense, use, useMemo } from 'react';
import { words } from '../../core/interaction-map';
import { readObservedShard } from '../../core/observed-paths';
import type { ObservedManifest, ObservedShard } from '../../core/observed-paths';
import type { RecordedStep } from '../../core/recorded-paths';
import { Fingerprint, stepLabel } from './recorded-paths';

type ShardLoad = { shard: ObservedShard } | { error: string };
const requests = new Map<string, Promise<ShardLoad>>();

function requestShard(assetBase: URL, key: string): Promise<ShardLoad> {
  const url = new URL(`./observed-paths/${key}.json`, assetBase).href;
  const existing = requests.get(url);
  if (existing) return existing;
  const pending = tracedFetch(url).then(async response => {
    if (!response.ok) throw new Error(`The saved paths could not be loaded (HTTP ${response.status}).`);
    return { shard: readObservedShard(await response.json()) };
  }).catch((error: unknown) => ({ error: error instanceof Error ? error.message : 'The saved paths could not be loaded.' }));
  requests.set(url, pending);
  return pending;
}

function pathLabel(shard: ObservedShard, path: ObservedShard['paths'][number]): string {
  const steps = path.steps;
  const first = shard.steps[steps[0]]?.before.route ?? 'Fixture start';
  const last = shard.steps[steps.at(-1) ?? -1]?.after.route ?? first;
  const route = first === last ? first : `${first} → ${last}`;
  return `${path.name ?? route} · ${steps.length} ${steps.length === 1 ? 'step' : 'steps'}`;
}

export function ObservedInspector({ manifest, assetBase, shardKey, action, pathId, position, previews, openShard, openStep, close }: {
  manifest: ObservedManifest; assetBase: URL; shardKey: string; action?: string; pathId?: string; position: number;
  previews: string[]; openShard: (key: string) => void;
  openStep: (key: string, path: string, position: number, step: RecordedStep) => void; close: () => void;
}) {
  const allowed = action ? new Set((manifest.actions[action] ?? []).map(item => item.shard)) : undefined;
  const shards = allowed ? manifest.shards.filter(item => allowed.has(item.key)) : manifest.shards;
  const valid = /^[a-f0-9]{64}$/.test(shardKey) && shards.some(item => item.key === shardKey);
  return <aside className="map-inspector" aria-label="Observed paths">
    <button className="map-back" type="button" onClick={close}><ArrowLeft size={15} />Interaction details</button>
    <h2>Observed paths</h2>
    <label className="map-detail-section map-replay-picker">Fixture and build
      <select data-testid="Observed-Fixture" value={valid ? shardKey : ''} onChange={event => openShard(event.currentTarget.value)}>
        <option value="">Choose a fixture and build</option>
        {shards.map(item => <option key={item.key} value={item.key}>
          {item.fixture} · {item.platform} · {item.build.slice(0, 9)}
        </option>)}
      </select>
    </label>
    {valid && <Suspense fallback={<p role="status">Loading saved paths…</p>}>
      <ObservedPaths key={shardKey} pending={requestShard(assetBase, shardKey)} action={action} pathId={pathId}
        position={position} previews={previews} open={(id, step, entry) => openStep(shardKey, id, step, entry)} />
    </Suspense>}
  </aside>;
}

function ObservedPaths({ pending, action, pathId, position, previews, open }: {
  pending: Promise<ShardLoad>; action?: string; pathId?: string; position: number;
  previews: string[]; open: (path: string, position: number, step: RecordedStep) => void;
}) {
  const reply = use(pending);
  if ('error' in reply) return <p role="alert">{reply.error}</p>;
  return <ShardPaths shard={reply.shard} action={action} pathId={pathId} position={position}
    previews={previews} open={open} />;
}

function ShardPaths({ shard, action, pathId, position, previews, open }: {
  shard: ObservedShard; action?: string; pathId?: string; position: number;
  previews: string[]; open: (path: string, position: number, step: RecordedStep) => void;
}) {
  const paths = useMemo(() => shard.paths.flatMap(path => {
    const first = action
      ? path.steps.findIndex(index => shard.steps[index].staticActions.some(item => item.candidate === action))
      : 0;
    return first < 0 && path.id !== pathId ? [] : [{ path, first: Math.max(first, 0) }];
  }), [shard, action, pathId]);
  const path = paths.find(item => item.path.id === pathId)?.path;
  const active = path ? shard.steps[path.steps[position]] : undefined;
  return <>
    <label className="map-detail-section map-replay-picker">Saved path
      <select data-testid="Observed-Path" value={path?.id ?? ''} onChange={event => {
        const selected = paths.find(item => item.path.id === event.currentTarget.value);
        const first = selected && shard.steps[selected.path.steps[selected.first]];
        if (selected && first) open(selected.path.id, selected.first, first);
      }}>
        <option value="" disabled>Choose a saved path</option>
        {paths.map(({ path: item }) => <option key={item.id} value={item.id} disabled={item.steps.length === 0}>
          {pathLabel(shard, item)}
        </option>)}
      </select>
    </label>
    {path && <ol className="map-effects">{path.steps.map((index, step) => {
      const entry = shard.steps[index];
      return <li key={step}><button type="button" data-testid={`Observed-Step-${step}`}
        aria-current={position === step ? 'step' : undefined} onClick={() => open(path.id, step, entry)}>
        <span className="map-effect-name">{stepLabel(entry)}</span>
        <span className="map-effect-outcome">{entry.staticActions.length ? [...new Set(entry.staticActions.map(item => words(item.status)))].join(', ') : 'Unmatched action'}</span>
        <ArrowRight size={14} />
      </button></li>;
    })}</ol>}
    {active && <div className="map-replay-screens">
      <Fingerprint label="Before" screen={active.before} previews={previews} />
      <Fingerprint label="After" screen={active.after} previews={previews} />
    </div>}
  </>;
}
