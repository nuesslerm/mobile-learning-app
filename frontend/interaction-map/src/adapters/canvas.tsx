import { Crosshair, GitBranch, Layers, Minus, Plus } from 'lucide-react';
import { useCallback, useMemo, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import { actionName, groupKey, outcome } from '../core/interaction-map';
import type { Action, RouteGroup } from '../core/interaction-map';

type Selection = { route?: string; action?: string; branch?: string };
type Tile = {
  id: string;
  top: number;
  left: number;
  label: string;
  meta: string;
  kind: 'route' | 'action' | 'state' | 'unresolved';
  selection: Selection;
};
type Wire = { from: string; to: string; unresolved?: boolean };
type Lane = { label: string; left: number; top: number };
type Scene = { tiles: Tile[]; wires: Wire[]; lanes: Lane[]; width: number; height: number };
type Props = {
  groups: RouteGroup[];
  visible: RouteGroup[];
  current?: RouteGroup;
  actions: Action[];
  branchTriggers: ReadonlyMap<string, string[]>;
  selection: Selection;
  highlighted: Set<string>;
  showConnections: boolean;
  choose: (selection: Selection) => void;
};

const TILE_WIDTH = 206;
const TILE_HEIGHT = 53;
const ROW = 67;

function overview(groups: RouteGroup[], visible: RouteGroup[]): Scene {
  const tiles: Tile[] = [];
  const lanes: Lane[] = [];
  const families = new Map<string, RouteGroup[]>();
  for (const group of visible) {
    const siblings = families.get(group.family) ?? [];
    siblings.push(group);
    families.set(group.family, siblings);
  }
  let column = 0;
  let height = 0;
  for (const [family, members] of families) {
    lanes.push({ label: family, left: 24 + column * 242, top: 24 });
    for (const [index, group] of members.entries()) {
      tiles.push({
        id: group.id, left: 24 + column * 242, top: 54 + index * ROW,
        label: group.label, meta: group.path, kind: 'route', selection: { route: group.id },
      });
    }
    column += 1;
    height = Math.max(height, 100 + members.length * ROW);
  }
  const visibleIds = new Set(tiles.map(tile => tile.id));
  const links = new Map<string, Wire>();
  for (const group of groups) {
    if (!visibleIds.has(group.id)) continue;
    for (const action of group.actions) {
      if (!action.to || action.to.state.kind !== 'base') continue;
      const to = groupKey(action.to);
      if (to !== group.id && visibleIds.has(to)) links.set(JSON.stringify([group.id, to]), { from: group.id, to });
    }
  }
  return { tiles, lanes, wires: [...links.values()], width: Math.max(420, column * 242 + 24), height: Math.max(440, height) };
}

function outcomeTile(id: string, action: Action, group: string, top: number): Tile {
  const tile = { id, left: 562, top, label: outcome(action), meta: action.edge.resolution };
  if (action.to?.state.kind === 'base') return { ...tile, kind: 'route', selection: { route: groupKey(action.to) } };
  return { ...tile, kind: action.to ? 'state' : 'unresolved', selection: { route: group, action: action.id } };
}

function focus(group: RouteGroup, actions: Action[], branchTriggers: ReadonlyMap<string, string[]>): Scene {
  const lanes = [{ label: 'Screen', left: 26, top: 26 }, { label: 'Actions', left: 294, top: 26 },
    { label: 'Destination or state', left: 562, top: 26 }];
  const tiles: Tile[] = [{
    id: 'root', left: 26, top: 57, label: group.label, meta: group.path, kind: 'route', selection: { route: group.id },
  }];
  const wires: Wire[] = [];
  const outcomes = new Map<string, Tile>();
  const views = new Set(group.branches.map(branch => branch.id));
  for (const [index, action] of actions.entries()) {
    const top = 57 + index * ROW;
    tiles.push({ id: action.id, left: 294, top, label: actionName(action), meta: action.event ?? action.action,
      kind: 'action', selection: { route: group.id, action: action.id } });
    const origin = action.from.state.branch;
    wires.push({ from: origin && views.has(origin) ? origin : 'root', to: action.id });
    const target = action.to?.id ?? 'unresolved';
    if (!outcomes.has(target)) outcomes.set(target, outcomeTile(target, action, group.id, top));
    wires.push({ from: action.id, to: target, unresolved: !action.to });
  }
  tiles.push(...outcomes.values());
  const branchTop = 90 + actions.length * ROW;
  if (group.branches.length) lanes.push({ label: 'Rendered views', left: 562, top: branchTop });
  const actionIds = new Set(actions.map(action => action.id));
  for (const [index, branch] of group.branches.entries()) {
    const top = branchTop + 29 + index * ROW;
    tiles.push({
      id: branch.id, left: 562, top, label: branch.selector?.value ?? branch.label ?? branch.status,
      meta: branch.status, kind: 'state', selection: { route: group.id, branch: branch.id },
    });
    const triggers = (branchTriggers.get(branch.id) ?? []).filter(id => actionIds.has(id));
    for (const from of triggers.length ? triggers : ['root']) wires.push({ from, to: branch.id });
  }
  return { tiles, lanes, wires, width: 800, height: Math.max(440, branchTop + 46 + group.branches.length * ROW) };
}

const clamp = (value: number) => Math.min(1.6, Math.max(0.45, value));
const iconFor = { route: Layers, action: GitBranch, state: Layers, unresolved: GitBranch };

export function InteractionCanvas({ groups, visible, current, actions, branchTriggers, selection, highlighted, showConnections, choose }: Props) {
  const viewport = useRef<HTMLDivElement | null>(null);
  const position = useRef<{ x: number; y: number; left: number; top: number } | null>(null);
  const [manualZoom, setManualZoom] = useState<number>();
  const [viewportWidth, setViewportWidth] = useState(0);
  const scene = useMemo(() => current ? focus(current, actions, branchTriggers) : overview(groups, visible),
    [groups, visible, current, actions, branchTriggers]);
  const tiles = useMemo(() => new Map(scene.tiles.map(tile => [tile.id, tile])), [scene.tiles]);
  const selected = selection.action ?? selection.branch;

  const zoom = manualZoom ?? (viewportWidth ? selectedRouteZoom(viewportWidth, scene.width, Boolean(current)) : 1);
  const bindViewport = useCallback((window: HTMLDivElement | null) => {
    viewport.current = window;
    if (!window) return;
    const observer = new ResizeObserver(() => setViewportWidth(window.clientWidth));
    observer.observe(window);
    return () => observer.disconnect();
  }, []);

  function fit() {
    if (viewport.current) {
      setManualZoom(undefined);
      viewport.current.scrollTo(0, 0);
    }
  }

  function begin(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType === 'touch' || event.button !== 0 ||
        (event.target instanceof Element && event.target.closest('button'))) return;
    const window = event.currentTarget;
    position.current = { x: event.clientX, y: event.clientY, left: window.scrollLeft, top: window.scrollTop };
    window.setPointerCapture(event.pointerId);
  }
  function pan(event: PointerEvent<HTMLDivElement>) {
    const start = position.current;
    if (start) event.currentTarget.scrollTo(start.left + start.x - event.clientX, start.top + start.y - event.clientY);
  }
  function end() {
    position.current = null;
  }

  return <section className="map-canvas" aria-label="Interaction graph">
    <div className="map-view" ref={bindViewport} onPointerDown={begin} onPointerMove={pan}
      onPointerUp={end} onPointerCancel={end}>
      {scene.tiles.length === 0 && <p className="map-canvas-empty">No routes match the current filters.</p>}
      <div className="map-size" style={{ width: scene.width * zoom, height: scene.height * zoom }}>
        <div className="map-scene" style={{ width: scene.width, height: scene.height, transform: `scale(${zoom})` }}>
          <svg width={scene.width} height={scene.height} className="map-wires" aria-hidden="true">
            {(showConnections || current ? scene.wires : []).map(wire => {
              const from = tiles.get(wire.from);
              const to = tiles.get(wire.to);
              if (!from || !to) return null;
              const backwards = to.left < from.left;
              const x1 = from.left + (backwards ? 0 : TILE_WIDTH);
              const x2 = to.left + (backwards ? TILE_WIDTH : 0);
              const y1 = from.top + TILE_HEIGHT / 2;
              const y2 = to.top + TILE_HEIGHT / 2;
              const bend = Math.max(32, Math.abs(x2 - x1) / 2) * (backwards ? -1 : 1);
              return <path key={`${wire.from}-${wire.to}`} d={`M${x1} ${y1} C${x1 + bend} ${y1} ${x2 - bend} ${y2} ${x2} ${y2}`}
                data-from={wire.from} data-to={wire.to} data-active={wire.from === selected || wire.to === selected}
                data-unresolved={wire.unresolved ?? false} />;
            })}
          </svg>
          {scene.lanes.map(lane => <span className="map-lane" key={lane.label} style={{ left: lane.left, top: lane.top }}>{lane.label}</span>)}
          {scene.tiles.map(tile => {
            const Glyph = iconFor[tile.kind];
            return <button type="button" className="map-tile" key={tile.id} data-kind={tile.kind} data-active={tile.id === selected}
              data-path={highlighted.has(tile.id)}
              aria-pressed={tile.id === selected} onClick={() => choose(tile.selection)}
              style={{ left: tile.left, top: tile.top, width: TILE_WIDTH, height: TILE_HEIGHT }}>
              <Glyph size={15} aria-hidden="true" />
              <span><strong>{tile.label}</strong><small>{tile.meta}</small></span>
            </button>;
          })}
        </div>
      </div>
    </div>
    <div className="map-zoom" aria-label="Graph zoom">
      <button type="button" aria-label="Zoom out" disabled={zoom <= 0.45} onClick={() => setManualZoom(clamp(zoom - 0.15))}><Minus size={16} /></button>
      <output>{Math.round(zoom * 100)}%</output>
      <button type="button" aria-label="Zoom in" disabled={zoom >= 1.6} onClick={() => setManualZoom(clamp(zoom + 0.15))}><Plus size={16} /></button>
      <button type="button" aria-label="Fit graph" onClick={fit}><Crosshair size={16} /></button>
    </div>
  </section>;
}

function selectedRouteZoom(viewport: number, width: number, focused: boolean): number {
  return Math.min(1, clamp((viewport - 16) / width), focused ? 1 : 0.95);
}
