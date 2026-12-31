import { createHash } from 'node:crypto';
import { SCHEMA } from './map.mts';
import type { Interaction, InteractionMap, Route } from './map.mts';
import type { Selector } from './source.mts';

export const CONTRACT_SCHEMA = 'fuzzer-navigation-contracts/1';
const NAVIGATION = new Set(['link', 'push', 'navigate', 'replace']);
const SHEET_OPENS = new Set(['sheet-open', 'open']);

type Reference = {
  candidate: string;
  selector: Required<Pick<Selector, 'strategy' | 'value'>> | null;
  source: Interaction['source'];
};
type Check = {
  kind: 'drawer-push-return' | 'sidebar-entry' | 'sidebar-child-return' | 'deep-link' | 'sheet-dismiss';
  route: string;
  entry: Reference | null;
  interaction: Reference | null;
  target: string | null;
  runnable: boolean;
  expect: string;
  parametersRequired?: boolean;
};
type Risk = {
  kind: 'sidebar-root-can-expose-back';
  route: string;
  entry: Reference;
  interaction: Reference;
  possibleTarget: string | null;
  certainty: 'runtime-dependent';
};

function targetRoute(action: Interaction): string | null {
  const target = action.target;
  if (typeof target !== 'string' || !target.startsWith('/') || target.startsWith('//')) return null;
  return target.split(/[?#]/, 1)[0].replace(/\/+$/, '') || '/';
}

function contract({
  entry = null, interaction = null, target = null, ...check
}: Omit<Check, 'entry' | 'interaction' | 'target'> & Partial<Pick<Check, 'entry' | 'interaction' | 'target'>>) {
  const key = [check.kind, check.route, entry?.candidate ?? null, interaction?.candidate ?? null, target];
  const encoded = JSON.stringify(key).replace(/[\u007f-\uffff]/g, character =>
    '\\u' + character.charCodeAt(0).toString(16).padStart(4, '0'));
  const id = createHash('sha256').update(encoded).digest('hex');
  return { ...check, entry, interaction, target, id };
}

function reference(action: Interaction): Reference {
  const control = action.selector;
  const selector = control?.value && (control.strategy === 'id' || control.strategy === 'text')
    ? { strategy: control.strategy, value: control.value } : null;
  return { candidate: action.id, selector, source: action.source };
}

type Entered = { route: string; entry: Reference; routes: ReadonlyMap<string, Route> };

/** What a screen the sidebar opens has to keep true of the screens it leads to. */
function childReturn({ route, entry, routes }: Entered, child: Interaction) {
  const destination = targetRoute(child);
  if (!NAVIGATION.has(child.action) || !destination || destination === route) return [];
  const interaction = reference(child);
  const canGoBack = child.action !== 'replace' && routes.get(destination)?.dynamic === false;
  return [contract({
    kind: 'sidebar-child-return', route, entry, interaction, target: destination,
    runnable: Boolean(entry.selector && interaction.selector && canGoBack),
    expect: 'Back returns to the sidebar destination and its menu reopens the sidebar',
  })];
}

function screenChecks({ route, dynamic }: Route, actions: readonly Interaction[]) {
  const checks = [contract({
    kind: 'deep-link', route, runnable: !dynamic, parametersRequired: dynamic,
    expect: 'a direct entry resolves and supplies the expected header controls',
  })];
  for (const action of actions) {
    if (!SHEET_OPENS.has(action.action) || !action.target) continue;
    const interaction = reference(action);
    checks.push(contract({
      kind: 'sheet-dismiss', route, interaction, target: action.target,
      runnable: Boolean(interaction.selector && !dynamic),
      expect: 'the sheet can be dismissed and the source screen remains usable',
    }));
  }
  return checks;
}

export function plan(mapping: InteractionMap) {
  if (mapping?.schema !== SCHEMA || !Array.isArray(mapping.routes) || !Array.isArray(mapping.interactions)) {
    throw new Error(`Expected a ${SCHEMA} document`);
  }
  const routes = new Map<string, Route>(mapping.routes.map(route => [route.route, route]));
  const byRoute = Map.groupBy(mapping.interactions, candidate => candidate.route);
  const checks: ReturnType<typeof contract>[] = [];
  const risks: Risk[] = [];
  for (const action of byRoute.get(null) ?? []) {
    const route = targetRoute(action);
    if (!route || !routes.has(route)) continue;
    const entry = reference(action);
    if (action.entryMode === 'open-drawer' && action.action === 'push') {
      checks.push(contract({
        kind: 'drawer-push-return', route, entry, runnable: Boolean(entry.selector),
        expect: 'Back closes the pushed screen and reveals the previously open sidebar',
      }));
      continue;
    }
    if (action.entryMode !== 'sidebar') continue;
    checks.push(contract({
      kind: 'sidebar-entry', route, entry, runnable: Boolean(entry.selector),
      expect: 'the destination opens and its menu reopens the sidebar',
    }));
    for (const child of byRoute.get(route) ?? []) {
      if (child.event === 'onBack' && child.action === 'back') {
        risks.push({
          kind: 'sidebar-root-can-expose-back', route, entry, interaction: reference(child),
          possibleTarget: targetRoute(child), certainty: 'runtime-dependent',
        });
      }
      checks.push(...childReturn({ route, entry, routes }, child));
    }
  }

  for (const screen of routes.values()) checks.push(...screenChecks(screen, byRoute.get(screen.route) ?? []));
  return { schema: CONTRACT_SCHEMA, checks, risks };
}
