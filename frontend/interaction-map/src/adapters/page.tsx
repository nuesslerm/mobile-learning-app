import { ArrowDownToLine, BookOpen, GitBranch, Layers, Search } from 'lucide-react';
import { tracedFetch } from '@lib/tracing';
import { Suspense, use, useState, useSyncExternalStore } from 'react';
import { filterMap, groupKey, readMap } from '../core/interaction-map';
import type { MapIndex, Resolution, RouteGroup } from '../core/interaction-map';
import { readObservedManifest } from '../core/observed-paths';
import type { ObservedManifest } from '../core/observed-paths';
import { readReplayLinks } from '../core/recorded-paths';
import type { RecordedStep, ReplayLinks } from '../core/recorded-paths';
import { InteractionCanvas } from './canvas';
import { Inspector } from './inspector';
import type { Selection } from './inspector';
import { ObservedInspector } from './observed-paths';
import { ReplayInspector } from './recorded-paths';

type Filter = 'all' | Resolution;
type ReplayLoad = { replays?: ReplayLinks; replayError?: string };
type ObservedLoad = { observed?: ObservedManifest; observedError?: string };
type Load = ReplayLoad & ObservedLoad & { map?: MapIndex; error?: string };

const FILTERS: readonly [Filter, string][] = [
  ['all', 'All effects'], ['resolved', 'Resolved'], ['conditional', 'Conditional'], ['unresolved', 'Unresolved'],
];

function selectionFromHash(hash: string): Selection {
  const values = new URLSearchParams(hash.slice(1));
  const step = Number(values.get('step'));
  return { route: values.get('route') ?? undefined, action: values.get('action') ?? undefined,
    branch: values.get('view') ?? undefined, replay: values.get('replay') ?? undefined,
    observed: values.get('observed') ?? undefined, path: values.get('path') ?? undefined,
    observedAction: values.get('via') ?? undefined,
    step: Number.isSafeInteger(step) && step > 0 ? step : 0 };
}

function moveHash(selection: Selection): void {
  const params = new URLSearchParams();
  if (selection.route) params.set('route', selection.route);
  if (selection.action) params.set('action', selection.action);
  if (selection.branch) params.set('view', selection.branch);
  if (selection.replay !== undefined) params.set('replay', selection.replay);
  if (selection.observed !== undefined) params.set('observed', selection.observed);
  if (selection.path) params.set('path', selection.path);
  if (selection.observedAction) params.set('via', selection.observedAction);
  if (selection.step) params.set('step', String(selection.step));
  location.hash = params.toString();
}

function subscribeToHash(listener: () => void): () => void {
  window.addEventListener('hashchange', listener);
  return () => window.removeEventListener('hashchange', listener);
}

function readHash(): string {
  return location.hash;
}

/** The tiles a replay went through: the actions of the open route, or the routes of the overview. */
function replayedTiles(map: MapIndex, steps: readonly RecordedStep[], current: RouteGroup | undefined): Set<string> {
  const seen = steps.flatMap(step => step.staticActions)
    .filter(evidence => evidence.status === 'observed' || evidence.status === 'replay-verified')
    .flatMap(evidence => map.byAction.get(evidence.candidate) ?? []);
  return new Set(seen.map(action => current ? action.id : groupKey(action.from)));
}

function Evidence({ label, shown, error, selected, open }: { label: string; shown: boolean; error?: string; selected: boolean; open: () => void }) {
  return <>
    {shown && <button type="button" className="map-home" aria-pressed={selected} onClick={open}><BookOpen size={16} />{label}</button>}
    {error && <p className="map-muted" role="status">{error}</p>}
  </>;
}

function RouteList({ visible, current }: { visible: RouteGroup[]; current?: RouteGroup }) {
  if (visible.length === 0) return <><p className="map-muted">No matching routes or controls.</p><div className="map-families" /></>;
  const families = [...new Set(visible.map(group => group.family))].map(label => ({ label, routes: visible.filter(group => group.family === label) }));
  return <div className="map-families">{families.map(({ label, routes }) => <details key={label} open>
    <summary>{label}<span>{routes.length}</span></summary>
    <ul>{routes.map(route => <li key={route.id}>
      <button type="button" data-testid={`InteractionMap-Route-${encodeURIComponent(route.id)}`}
        aria-pressed={route.id === current?.id} onClick={() => moveHash({ route: route.id })}>
        <strong>{route.label}</strong><small>{route.path}</small>
      </button>
    </li>)}</ul>
  </details>)}</div>;
}

function Explorer({ map, replays, replayError, observed, observedError, resource }: { map: MapIndex; resource: URL } & ReplayLoad & ObservedLoad) {
  const selection = selectionFromHash(useSyncExternalStore(subscribeToHash, readHash));
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState<Filter>('all');
  const [connections, setConnections] = useState(false);
  const current = selection.route ? map.byRoute.get(selection.route) : undefined;
  const action = selection.action ? map.byAction.get(selection.action) : undefined;
  const { visible, actionsOf } = filterMap(map.routes, search, filter);
  const actions = current ? actionsOf(current) : [];
  const highlighted = replayedTiles(map, replays?.paths.find(path => path.id === selection.replay)?.steps ?? [], current);

  function showStep(step: RecordedStep | undefined, target: Selection) {
    const matches = step?.staticActions ?? [];
    const match = matches.find(item => item.status === 'replay-verified' && map.byAction.has(item.candidate))
      ?? matches.find(item => item.status === 'observed' && map.byAction.has(item.candidate));
    const selected = match && map.byAction.get(match.candidate);
    setSearch('');
    setFilter('all');
    moveHash({ ...target, route: selected ? groupKey(selected.from) : step?.before.route ?? undefined,
      action: selected?.id });
  }

  function openReplay(id: string, position: number) {
    showStep(replays?.paths.find(path => path.id === id)?.steps[position], { replay: id, step: position });
  }

  function closeEvidence() {
    moveHash({ route: selection.route, action: selection.action });
  }

  return <main className="map-workspace">
    <nav className="map-nav" aria-label="Browse routes">
      <label className="map-search"><Search size={16} aria-hidden="true" />
        <input type="search" aria-label="Search routes and controls" placeholder="Search routes and controls" value={search}
          onChange={event => setSearch(event.currentTarget.value)} />
      </label>
      <button type="button" className="map-home" aria-pressed={!current && selection.replay === undefined && selection.observed === undefined}
        onClick={() => moveHash({})}><Layers size={16} />All routes</button>
      <Evidence label="Replays" shown={replays !== undefined} error={replayError} selected={selection.replay !== undefined} open={() => openReplay('', 0)} />
      <Evidence label="Observed paths" shown={observed !== undefined} error={observedError} selected={selection.observed !== undefined}
        open={() => moveHash({ observed: '' })} />
      <RouteList visible={visible} current={current} />
    </nav>
    <div className="map-center">
      <div className="map-toolbar">
        <span><GitBranch size={16} aria-hidden="true" />{current ? current.path : 'All routes'}</span>
        <div className="map-options">
          {!current && <label><input type="checkbox" checked={connections} onChange={event => setConnections(event.target.checked)} />Route links</label>}
          <select aria-label="Filter by resolution" value={filter} onChange={event => setFilter(event.target.value as Filter)}>
            {FILTERS.map(([value, name]) => <option key={value} value={value}>{name}</option>)}
          </select>
        </div>
      </div>
      <InteractionCanvas key={current?.id} groups={map.routes} visible={visible} current={current} actions={actions}
        branchTriggers={map.branchTriggers}
        selection={selection} highlighted={highlighted} showConnections={connections} choose={moveHash} />
    </div>
    {observed && selection.observed !== undefined
      ? <ObservedInspector manifest={observed} assetBase={resource} shardKey={selection.observed} action={selection.observedAction}
          pathId={selection.path} position={selection.step ?? 0} previews={replays?.previews ?? []}
          openShard={key => moveHash({ observed: key, observedAction: selection.observedAction })}
          openStep={(key, path, position, step) => showStep(step, {
            observed: key, observedAction: selection.observedAction, path, step: position,
          })} close={closeEvidence} />
      : replays && selection.replay !== undefined
      ? <ReplayInspector links={replays} replay={selection.replay} position={selection.step ?? 0}
          open={openReplay} close={closeEvidence} />
      : <Inspector map={map} current={current} action={action} branchId={selection.branch} actions={actions}
          choose={moveHash} replays={replays} openReplay={openReplay} observed={observed} />}
  </main>;
}

export function loadInteractionMap(resource: URL): Promise<Load> {
  const replays: Promise<ReplayLoad> = tracedFetch(new URL('./replay-evidence.json', resource).href).then(async response => {
    if (response.status === 404) return {};
    if (!response.ok) throw new Error(`The replay index could not be loaded (HTTP ${response.status}).`);
    return { replays: readReplayLinks(await response.json()) };
  }).catch((error: unknown) => ({
    replayError: error instanceof Error ? error.message : 'The replay index could not be loaded.',
  }));
  const observed: Promise<ObservedLoad> = tracedFetch(new URL('./observed-paths/index.json', resource).href).then(async response => {
    if (response.status === 404) return {};
    if (!response.ok) throw new Error(`The observed-path index could not be loaded (HTTP ${response.status}).`);
    return { observed: readObservedManifest(await response.json()) };
  }).catch((error: unknown) => ({
    observedError: error instanceof Error ? error.message : 'The observed-path index could not be loaded.',
  }));
  return tracedFetch(resource.href).then(async response => {
    if (!response.ok) throw new Error(`The graph could not be loaded (HTTP ${response.status}).`);
    return { map: readMap(await response.json()), ...await replays, ...await observed };
  }).catch((error: unknown) => ({ error: error instanceof Error ? error.message : 'The graph could not be loaded.' }));
}

function MapContent({ pending, resource }: { pending: Promise<Load>; resource: URL }) {
  const load = use(pending);
  if (load.map) return <Explorer map={load.map} replays={load.replays} replayError={load.replayError}
    observed={load.observed} observedError={load.observedError} resource={resource} />;
  return <main className="map-load" role="alert">
    <p>{load.error}</p>
    <button type="button" onClick={() => location.reload()}>Reload graph</button>
  </main>;
}

export function InteractionMapPage({ resource, pending }: { resource: URL; pending: Promise<Load> }) {
  return <>
    <header className="map-header">
      <h1>App interaction map</h1>
      <div className="map-header-links">
        <a href="../dfs-crawl/"><BookOpen size={16} aria-hidden="true" />Recorded flows</a>
        <a href={resource.href} download><ArrowDownToLine size={16} aria-hidden="true" />Graph JSON</a>
      </div>
    </header>
    <Suspense fallback={<main className="map-load" role="status"><p>Loading the interaction graph…</p></main>}>
      <MapContent pending={pending} resource={resource} />
    </Suspense>
  </>;
}
