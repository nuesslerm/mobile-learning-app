import path from 'node:path';
import type * as ts from 'typescript';
import { buildGraph } from './graph.mts';
import type { InteractionGraph } from './graph.mts';
import { classifyRender, overlayBindings, renderBindings } from './render-states.mts';
import type { RenderBranch } from './render-states.mts';
import { runtimeEffects } from './runtime-effects.mts';
import type { StateEffect, StateValue } from './state-effects.mts';
import {
  ACTION_PROPS, constInitializer, FALLBACK_KINDS, gestures, guardContext, handlerActions, isSheet, isSkinControl, literal, location, mappedSelector, properties,
  renderedLabel, selector, sheetSetters, stableId, targetAlternatives, unwrap, webHost, withoutValue, withTestIdTemplate,
} from './source.mts';
import type { ClipboardEffect, Compiler, Condition, ConnectionRequest, Declaration, EditorHistory, EditorInsert, Effect, GuardBranch, GuardContext, KeyboardDismiss, Props, RouteParams, Selector, ShareRequest, SheetDismiss, SourceFilter } from './source.mts';

export const SCHEMA = 'fuzzer-interaction-map/1';
const ROUTE_FILE = /\.[jt]sx?$/;

export type Route = { route: string; source: string; dynamic: boolean; entryModes: string[]; resolution: Resolution };
type Resolution = 'resolved' | 'conditional' | 'unresolved';
export type Interaction = {
  id: string;
  route: string | null;
  entryMode: string | null;
  layout?: string;
  component: string;
  element?: string;
  action: string;
  event?: string;
  selector: Selector | null;
  label?: string | null;
  target: string | null;
  targetExpression?: string;
  externalHost?: string;
  targetSegments?: (string | null)[];
  resolution: Resolution;
  conditions: Condition[];
  template: boolean;
  source: ReturnType<typeof location>;
  handlerExpression?: string;
  queryRefetch?: string;
  editorHistory?: EditorHistory;
  clipboardEffect?: ClipboardEffect;
  editorInsert?: EditorInsert;
  keyboardDismiss?: KeyboardDismiss;
  shareRequest?: ShareRequest;
  routeParams?: RouteParams;
  browserRequest?: ConnectionRequest;
  terminalRequest?: ConnectionRequest;
  sheetDismiss?: SheetDismiss;
  abortRequest?: string;
  stateEffect?: { storage: "local" | "zustand" | "animated" | "ref"; binding: string; state: string; value: StateValue; store?: string; operation?: string; storeArguments?: readonly string[]; source: ReturnType<typeof location> };
};
export type InteractionMap = { schema: typeof SCHEMA; routes: Route[]; interactions: Interaction[]; renderBranches?: RenderBranch[]; graph?: InteractionGraph };
type Context = {
  relative: (filename: string) => string;
  declaration: Declaration;
  returnedMember: (access: ts.PropertyAccessExpression | ts.Identifier, declaration: Declaration) => ts.Node | undefined;
  promise: (node: ts.Expression) => boolean;
  isQueryRefetch: (node: ts.Node) => boolean;
  runtimeEffect: (node: ts.CallExpression | ts.PropertyAccessExpression) => Effect | undefined;
  externalUrlHost: (input: ts.Node) => string | undefined;
  isUseRef: (expression: ts.Expression) => boolean;
  isSource: SourceFilter;
};
type Entry = { route: string | null; source: string; entryMode?: string };
type Sources = { program: ts.Program; files: string[]; layouts: string[]; registry: string; router: string };

function bindingScope(ts: Compiler, binding: ts.Node): string[] {
  const scopes: string[] = [];
  for (let cursor: ts.Node = binding; cursor.parent; cursor = cursor.parent) {
    if (ts.isFunctionLike(cursor)) {
      const parent = cursor.parent;
      scopes.unshift(cursor.name?.getText() ?? (
        ts.isVariableDeclaration(parent) ? parent.name.getText() : 'anonymous'
      ));
    }
  }
  return scopes;
}

function bindingId(ts: Compiler, relative: Context['relative'], declaration: ts.Node, state: string, store?: string): string {
  return stableId([relative(declaration.getSourceFile().fileName), bindingScope(ts, declaration), store ?? null, state]);
}

function routeOf(app: string, filename: string): string {
  const parts = path.relative(app, filename).replace(ROUTE_FILE, '').split(path.sep)
    .filter(part => !(part.startsWith('(') && part.endsWith(')')));
  if (parts.at(-1) === 'index') parts.pop();
  return '/' + parts.join('/');
}

function symbolResolver(ts: Compiler, checker: ts.TypeChecker) {
  function resolve(symbol: ts.Symbol | undefined) {
    return symbol && (symbol.flags & ts.SymbolFlags.Alias) ? checker.getAliasedSymbol(symbol) : symbol;
  }
  function objectMember(object: ts.ObjectLiteralExpression, member: string): ts.Node | undefined {
    for (const property of [...object.properties].reverse()) {
      if (ts.isSpreadAssignment(property) || (property.name && ts.isComputedPropertyName(property.name))) return;
      if (!property.name || (!ts.isIdentifier(property.name) && !ts.isStringLiteral(property.name)) ||
          property.name.text !== member) continue;
      if (ts.isPropertyAssignment(property)) return property.initializer;
      if (ts.isMethodDeclaration(property)) return property;
      if (ts.isShorthandPropertyAssignment(property)) {
        const symbol = resolve(checker.getShorthandAssignmentValueSymbol(property));
        return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
      }
      return;
    }
  }
  /** The member an access names and the expression it is read from, for `owner.member` and `const { member } = owner`. */
  function memberRead(access: ts.PropertyAccessExpression | ts.Identifier, declaration: Declaration):
    { member: string; owner: ts.Node | undefined } | undefined {
    if (ts.isPropertyAccessExpression(access)) return { member: access.name.text, owner: access.expression };
    const binding = declaration(access);
    if (!binding || !ts.isBindingElement(binding) || binding.initializer || binding.dotDotDotToken ||
        !ts.isObjectBindingPattern(binding.parent)) return;
    const name = binding.propertyName ?? binding.name;
    if (!ts.isIdentifier(name) && !ts.isStringLiteral(name)) return;
    return { member: name.text, owner: constInitializer(ts, binding.parent.parent) };
  }
  /** The object literal a function returns, when that is all it can return. */
  function returnedObject(factory: ts.Node | undefined): ts.ObjectLiteralExpression | undefined {
    const implementation = factory && ts.isVariableDeclaration(factory) ? unwrap(ts, factory.initializer) : factory;
    if (!implementation || (!ts.isFunctionDeclaration(implementation) && !ts.isFunctionExpression(implementation) &&
        !ts.isArrowFunction(implementation)) || !implementation.body) return;
    const { body } = implementation;
    const returns: (ts.Expression | undefined)[] = [];
    function collect(node: ts.Node): void {
      if (ts.isFunctionLike(node)) return;
      if (ts.isReturnStatement(node)) returns.push(node.expression);
      else ts.forEachChild(node, collect);
    }
    if (ts.isBlock(body)) collect(body);
    else returns.push(body);
    const result = returns.length === 1 ? unwrap(ts, returns[0]) : undefined;
    return result && ts.isObjectLiteralExpression(result) ? result : undefined;
  }
  return {
    declaration(node: ts.Node) {
      const owner = node.parent;
      const symbol = resolve(owner && ts.isShorthandPropertyAssignment(owner) && owner.name === node
        ? checker.getShorthandAssignmentValueSymbol(owner) : checker.getSymbolAtLocation(node));
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    },
    promise(node: ts.Expression) {
      const type = checker.getTypeAtLocation(node);
      if (!type.getProperty('then')) return false;
      const awaited = checker.getAwaitedType(type);
      return Boolean(awaited && awaited !== type);
    },
    isQueryRefetch(node: ts.Node) {
      return checker.getTypeAtLocation(node).getCallSignatures().some(signature => {
        const declaration = signature.getDeclaration();
        const member = ts.isFunctionTypeNode(declaration) ? declaration.parent : declaration;
        return (ts.isPropertySignature(member) || ts.isMethodSignature(member)) &&
          member.name.getText() === 'refetch' &&
          /\/node_modules\/@tanstack\/(?:react-query|query-core)\//.test(member.getSourceFile().fileName);
      });
    },
    isUseRef(expression: ts.Expression): boolean {
      const member = ts.isPropertyAccessExpression(expression);
      if (member && expression.name.text !== 'useRef') return false;
      const reference = member ? expression.expression : expression;
      const imported = checker.getSymbolAtLocation(reference)?.declarations?.[0];
      if (!imported) return false;
      const owner = ts.isImportSpecifier(imported) && !member && (imported.propertyName ?? imported.name).text === 'useRef'
        ? imported.parent.parent.parent
        : member && ts.isNamespaceImport(imported) ? imported.parent.parent
        : member && ts.isImportClause(imported) ? imported.parent : undefined;
      return !!owner && ts.isImportDeclaration(owner) && ts.isStringLiteral(owner.moduleSpecifier) && owner.moduleSpecifier.text === 'react';
    },
    externalUrlHost(input: ts.Node): string | undefined {
      const type = checker.getTypeAtLocation(input);
      if (type.isStringLiteral()) return webHost(type.value);
      if (type.flags & ts.TypeFlags.TemplateLiteral) {
        return webHost((type as ts.TemplateLiteralType).texts[0], false);
      }
    },
    runtimeEffect: runtimeEffects(ts, checker),
    returnedMember(access: ts.PropertyAccessExpression | ts.Identifier, declaration: Declaration) {
      const read = memberRead(access, declaration);
      if (!read) return;
      const { member } = read;
      const seen = new Set<ts.Node>();
      let initializer = unwrap(ts, read.owner);
      while (initializer && ts.isIdentifier(initializer) && !seen.has(initializer)) {
        seen.add(initializer);
        const binding = declaration(initializer);
        const value = binding && ts.isIdentifier(binding) ? binding : constInitializer(ts, binding);
        if (value && ts.isAsExpression(value) && value.type.getText() === 'const' &&
            ts.isObjectLiteralExpression(value.expression)) return objectMember(value.expression, member);
        initializer = unwrap(ts, value);
      }
      if (!initializer || !ts.isCallExpression(initializer)) return;
      const result = returnedObject(declaration(initializer.expression));
      return result && objectMember(result, member);
    },
    exported(source: ts.SourceFile | undefined, name: string) {
      const module = source && checker.getSymbolAtLocation(source);
      const symbol = module && resolve(checker.getExportsOfModule(module).find(item => item.name === name));
      return symbol?.valueDeclaration ?? symbol?.declarations?.[0];
    },
  };
}

function componentOf(ts: Compiler, node: ts.Node | undefined, declaration: Declaration,
                     seen = new Set<ts.Node>()): ts.SignatureDeclaration | null {
  node = unwrap(ts, node);
  if (!node || seen.has(node)) return null;
  seen.add(node);
  if (ts.isFunctionLike(node)) return node;
  if (ts.isVariableDeclaration(node)) return componentOf(ts, node.initializer, declaration, seen);
  if (ts.isExportAssignment(node)) return componentOf(ts, node.expression, declaration, seen);
  if (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)) {
    return componentOf(ts, declaration(node), declaration, seen);
  }
  if (ts.isCallExpression(node) && /(?:^|\.)(?:profiledRoute|memo|forwardRef)$/.test(node.expression.getText())) {
    for (const argument of node.arguments) {
      const component = componentOf(ts, argument, declaration, seen);
      if (component) return component;
    }
  }
  return null;
}

function drawerEntries(ts: Compiler, node: ts.Node | undefined, relative: Context["relative"]): Interaction[] {
  if (!node || !ts.isVariableDeclaration(node)) return [];
  const registry = unwrap(ts, node.initializer);
  if (!registry || !ts.isArrayLiteralExpression(registry)) return [];
  return registry.elements.filter(ts.isObjectLiteralExpression).flatMap(entry => {
    const props = new Map(entry.properties.filter(ts.isPropertyAssignment).map(prop => [prop.name.getText(), prop.initializer]));
    const target = literal(ts, props.get('href'));
    const control = literal(ts, props.get('testID'));
    return target && control ? [{
      id: stableId(['sidebar', control]), route: null, entryMode: 'sidebar', component: 'AppDrawerContent',
      action: 'sidebar-select', selector: { strategy: 'id', value: control }, label: literal(ts, props.get('label')),
      target, resolution: 'resolved', conditions: [{ expression: 'sidebar is open', when: true }],
      template: false, source: location(entry, relative),
    }] : [];
  });
}

function gestureControl(ts: Compiler, node: ts.JsxOpeningLikeElement): Selector | null {
  if (!ts.isJsxOpeningElement(node) || !ts.isJsxElement(node.parent)) return null;
  const targets = node.parent.children.flatMap(child => {
    const childNode = ts.isJsxElement(child) ? child.openingElement : child;
    if (!ts.isJsxOpeningElement(childNode) && !ts.isJsxSelfClosingElement(childNode)) return [];
    const control = selector(ts, properties(ts, childNode));
    return control ? [control] : [];
  });
  return targets.length === 1 ? targets[0] : null;
}

function forwardedOpenControl(ts: Compiler, component: ts.SignatureDeclaration | null,
                              declaration: Declaration, isSource: SourceFilter): Selector | null {
  const props = component?.parameters[0]?.name;
  if (!component || !isSource(component) || !props || !ts.isObjectBindingPattern(props)) return null;
  const open = props.elements.find(binding => (binding.propertyName ?? binding.name).getText() === 'onOpen');
  if (!open) return null;
  const owner = component;
  const controls: (Selector | null)[] = [];
  function visit(node: ts.Node): void {
    if (node !== owner && ts.isFunctionLike(node)) return;
    if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
      const attributes = properties(ts, node);
      const press = unwrap(ts, attributes.get('onPress'));
      if (press && ts.isIdentifier(press) && declaration(press) === open) {
        controls.push(guardContext(ts, node, owner).guards.length
          ? null : withTestIdTemplate(ts, selector(ts, attributes), attributes));
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(owner);
  return controls.length === 1 ? controls[0] : null;
}

function controlChoices(ts: Compiler, tag: string, event: string, props: Props,
                        declaration: Declaration): string[] | undefined {
  const control = tag === 'Tabs' && event === 'onValueChange' ? ['tabs', 'value'] :
    tag === 'CompactTabs' && event === 'onChange' ? ['items', 'id'] :
    tag === 'SegmentedControl' && event === 'onChange' ? ['options', 'value'] : undefined;
  if (!control) return undefined;
  const [property, field] = control;
  let list = unwrap(ts, props.get(property));
  if (list && ts.isIdentifier(list)) {
    const binding = declaration(list);
    const initializer = constInitializer(ts, binding);
    if (initializer) list = unwrap(ts, initializer);
  }
  if (!list || !ts.isArrayLiteralExpression(list)) return undefined;
  const values = list.elements.map(option => ts.isObjectLiteralExpression(option)
    ? literal(ts, option.properties.filter(ts.isPropertyAssignment).find(prop => prop.name.getText() === field)?.initializer)
    : null);
  return values.length && values.every(value => value !== null) ? [...new Set(values)] : undefined;
}

type SuppliedProps = { values: Props; complete: boolean };

function forwardedProps(ts: Compiler, node: ts.JsxOpeningLikeElement, declaration: Declaration,
                        rests: ReadonlyMap<ts.Node, SuppliedProps>): SuppliedProps {
  function spread(expression: ts.Expression): SuppliedProps | undefined {
    let value = unwrap(ts, expression);
    if (value && ts.isIdentifier(value)) {
      const binding = declaration(value);
      if (!binding) return;
      if (rests.has(binding)) return rests.get(binding);
      value = unwrap(ts, constInitializer(ts, binding));
    }
    if (!value || !ts.isObjectLiteralExpression(value)) return;
    const fields = new Map<string, ts.Node>();
    for (const property of value.properties) {
      if (!property.name || (!ts.isIdentifier(property.name) && !ts.isStringLiteral(property.name))) return;
      if (ts.isPropertyAssignment(property)) fields.set(property.name.text, property.initializer);
      else if (ts.isShorthandPropertyAssignment(property)) fields.set(property.name.text, property.name);
      else return;
    }
    return { values: fields, complete: true };
  }

  const props = new Map<string, ts.Node | undefined>();
  let complete = true;
  for (const attribute of node.attributes.properties) {
    if (ts.isJsxSpreadAttribute(attribute)) {
      const fields = spread(attribute.expression);
      if (!fields?.complete) {
        complete = false;
        props.clear();
      }
      if (fields) for (const [name, value] of fields.values) props.set(name, value);
    } else {
      const name = attribute.name.getText();
      const value = attribute.initializer;
      props.set(name, value && ts.isJsxExpression(value) ? value.expression : value);
    }
  }
  return { values: props, complete };
}

type Reached = (node: ts.Node) => boolean;
type JsxOpening = ts.JsxOpeningElement | ts.JsxSelfClosingElement;
type Inherited = {
  supplied: SuppliedProps;
  guards: GuardContext;
  bindings: ReadonlyMap<ts.Node, ts.Node>;
  absent: ReadonlySet<ts.Node>;
  reachable: boolean;
};
/** What a component's own code can refer to while its elements are read. */
type Scope = {
  owner: ts.SignatureDeclaration;
  name: string;
  inherited: Inherited;
  bindings: ReadonlyMap<ts.Node, ts.Node>;
  ownBindings: ReadonlyMap<ts.Node, ts.Node>;
  absent: ReadonlySet<ts.Node>;
  rests: ReadonlyMap<ts.Node, SuppliedProps>;
  sheets: ReadonlyMap<string, string>;
  resolve: Declaration;
  resolveOwn: Declaration;
  resolveMember: (access: ts.PropertyAccessExpression | ts.Identifier) => ts.Node | undefined;
  resolveRender: Declaration;
};
type Element = {
  node: JsxOpening;
  tag: string;
  own: GuardContext;
  reachable: boolean;
  declaredProps: Props;
  props: Props;
  control: Selector | null;
  label: Selector | null;
  guards: Condition[];
  branches: GuardBranch[];
  repeated: boolean;
  source: ReturnType<typeof location>;
};
type Overlay = { guards: Condition[]; binding: ts.Node };
type EventEffect = Effect & { event: string; identityKind?: string };

const REQUESTS = [
  'editorHistory', 'clipboardEffect', 'editorInsert', 'keyboardDismiss', 'shareRequest', 'routeParams', 'browserRequest',
  'terminalRequest', 'sheetDismiss', 'abortRequest',
] as const satisfies readonly (keyof Effect)[];
const DETAILS = ['handlerExpression', 'queryRefetch', ...REQUESTS] as const;
/** Effects that name their handler's identity after its event, however the handler reached the element. */
const ALWAYS_NAMED_BY_EVENT = [
  'sheetDismiss', 'afterRouteGate', 'fromParentDrawer', 'shareRequest', 'routeParams', 'fromSelectionInput', 'afterOptionalHandler',
] as const satisfies readonly (keyof Effect)[];
/** Effects that do so unless the component's own handler already had them. */
const NAMED_BY_EVENT_WHEN_FORWARDED = [
  'queryRefetch', 'editorHistory', 'clipboardEffect', 'editorInsert', 'keyboardDismiss', 'browserRequest', 'terminalRequest', 'afterPromise',
] as const satisfies readonly (keyof Effect)[];
/** Effects of a wrapper that leave the element inside it to be read as well. */
const LEAVES_CHILD_OPEN = [
  'queryRefetch', 'editorHistory', 'clipboardEffect', 'editorInsert', 'keyboardDismiss', 'browserRequest', 'terminalRequest',
  'sheetDismiss', 'abortRequest', 'afterPromise',
] as const satisfies readonly (keyof Effect)[];
const WRITES = new Set(['state-write', 'ref-write']);
const OPEN_KINDS = new Set([...WRITES, 'unknown-effect']);

function hasAny(effect: Effect | undefined, keys: readonly (keyof Effect)[]): boolean {
  return keys.some(key => Boolean(effect?.[key]));
}

function details(effect: Effect): Partial<Pick<Effect, typeof DETAILS[number]>> {
  return Object.fromEntries(DETAILS.filter(key => effect[key]).map(key => [key, effect[key]]));
}

function fieldName(binding: ts.BindingElement): string {
  return binding.propertyName?.getText() ?? binding.name.getText();
}

/** What the component's parameters stand for, given the props an element passes. */
function parameterBindings(ts: Compiler, owner: ts.SignatureDeclaration, { supplied, absent: parentAbsent }: Inherited, isAbsent: Reached) {
  const ownBindings = new Map<ts.Node, ts.Node>();
  const absent = new Set(parentAbsent);
  const rests = new Map<ts.Node, SuppliedProps>();
  const parameter = owner.parameters[0]?.name;
  const body = 'body' in owner ? owner.body : undefined;
  if (parameter && ts.isIdentifier(parameter) && body &&
      (!ts.isBlock(body) || (body.statements.length === 1 && ts.isReturnStatement(body.statements[0])))) {
    rests.set(owner.parameters[0], supplied);
  }
  if (!parameter || !ts.isObjectBindingPattern(parameter)) return { ownBindings, absent, rests };
  const fields = new Set(parameter.elements.filter(binding => !binding.dotDotDotToken).map(fieldName));
  for (const binding of parameter.elements) {
    if (binding.dotDotDotToken) {
      rests.set(binding, {
        values: new Map([...supplied.values].filter(([name]) => !fields.has(name))),
        complete: supplied.complete,
      });
      continue;
    }
    const name = fieldName(binding);
    const value = supplied.values.get(name);
    if (value) ownBindings.set(binding, value);
    const missing = value ? isAbsent(value) : supplied.complete && !supplied.values.has(name);
    if (!binding.initializer && missing) absent.add(binding);
  }
  return { ownBindings, absent, rests };
}

function componentName(owner: ts.SignatureDeclaration): string {
  const parentName = owner.parent && 'name' in owner.parent ? (owner.parent as ts.NamedDeclaration).name : undefined;
  return owner.name?.getText() ?? parentName?.getText() ?? 'anonymous';
}

function isSameState(first: StateEffect | undefined, second: StateEffect): boolean {
  return first?.declaration === second.declaration && first.state === second.state;
}

function resolutionOf(effect: Effect, targetExpression: string | undefined, conditional: boolean): Resolution {
  if (effect.handlerExpression || targetExpression) return 'unresolved';
  return conditional || hasAny(effect, REQUESTS) ? 'conditional' : 'resolved';
}

function leavesChildOpen(label: Selector | null, effects: readonly EventEffect[]): boolean {
  return (!label && effects.every(effect => effect.event === 'onBack')) ||
    effects.every(effect => OPEN_KINDS.has(effect.kind) || effect.kind.startsWith('gesture-') || hasAny(effect, LEAVES_CHILD_OPEN));
}

function collectRoute(ts: Compiler, context: Context, entry: Entry, component: ts.SignatureDeclaration | null,
                      renders: Map<string, RenderBranch>): Interaction[] {
  const { relative, declaration, returnedMember, promise, isQueryRefetch, runtimeEffect, externalUrlHost, isUseRef, isSource } = context;
  const active = new Set<ts.Node>();
  const candidates: Interaction[] = [];
  const occurrences = new Map<string, number>();
  const place = { route: entry.route, entryMode: entry.entryMode ?? null };
  const layout = entry.entryMode === 'layout' ? { layout: entry.source } : {};

  function scopeOf(owner: ts.SignatureDeclaration, inherited: Inherited): Scope {
    const own = parameterBindings(ts, owner, inherited, value => withoutValue(ts, value, declaration));
    const bindings = new Map([...inherited.bindings, ...own.ownBindings]);
    const resolveIn = (scope: ReadonlyMap<ts.Node, ts.Node>): Declaration => symbol => {
      const resolved = declaration(symbol);
      return resolved ? scope.get(resolved) ?? resolved : undefined;
    };
    const resolve = resolveIn(bindings);
    const resolveMember = (access: ts.PropertyAccessExpression | ts.Identifier) => returnedMember(access, resolve);
    return {
      owner, name: componentName(owner), inherited, bindings, ...own, sheets: sheetSetters(ts, owner),
      resolve, resolveOwn: resolveIn(own.ownBindings), resolveMember,
      resolveRender: node =>
        (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node) ? resolveMember(node) : undefined) ?? resolve(node),
    };
  }

  function cannotRender({ absent }: Scope, { expression, when }: GuardBranch): boolean {
    const guard = unwrap(ts, expression);
    const negated = guard && ts.isPrefixUnaryExpression(guard) && guard.operator === ts.SyntaxKind.ExclamationToken;
    const operand = unwrap(ts, negated ? guard.operand : guard);
    const binding = operand && ts.isIdentifier(operand) ? declaration(operand) : undefined;
    return when !== Boolean(negated) && binding !== undefined && absent.has(binding);
  }

  function elementOf(node: JsxOpening, scope: Scope): Element {
    const { inherited, bindings, resolve, owner } = scope;
    const own = guardContext(ts, node, owner);
    const declaredProps = properties(ts, node);
    const props = new Map([...declaredProps].map(([name, expression]) => {
      const binding = expression && ts.isIdentifier(expression) ? declaration(expression) : undefined;
      return [name, (binding && bindings.get(binding)) ?? expression];
    }));
    const control = selector(ts, props) ?? (props.has('gesture') ? gestureControl(ts, node) : null);
    return {
      node, tag: node.tagName.getText(), own, declaredProps, props, control,
      reachable: inherited.reachable && !own.branches?.some(branch => cannotRender(scope, branch)),
      label: control ?? renderedLabel(ts, node, resolve),
      guards: [...inherited.guards.guards, ...own.guards],
      branches: [...(inherited.guards.branches ?? []), ...(own.branches ?? [])],
      repeated: inherited.guards.repeated || own.repeated,
      source: location(node, relative),
    };
  }

  function overlayOf({ node, tag, props, own, guards, control, source }: Element, { name, resolveRender }: Scope): Overlay | undefined {
    const workspaceOptions = tag === 'WorkspaceOptions' && isSkinControl(ts, node.tagName, tag, declaration);
    if (!isSheet(tag) && !tag.endsWith('Viewer') && !workspaceOptions) return undefined;
    const visibility = unwrap(ts, props.get('open') ?? props.get('visible'));
    const controlled = visibility ? overlayBindings(ts, { expression: visibility as ts.Expression, when: true }, resolveRender) : [];
    const overlayGuards = visibility && visibility.kind !== ts.SyntaxKind.TrueKeyword
      ? [...guards, { expression: visibility.getText(), when: true }] : guards;
    const bindings = controlled.length ? controlled
      : (own.branches ?? []).flatMap(branch => overlayBindings(ts, branch, resolveRender));
    if (bindings.length) {
      const id = stableId([entry.source, source.path, name, tag, control, 'overlay', overlayGuards]);
      renders.set(id, {
        id, ...place, component: name, status: 'overlay', label: tag, source, selector: control, conditions: [...overlayGuards], ...layout,
        matches: bindings.map(({ declaration, field, store, match }) => ({ binding: bindingId(ts, relative, declaration, field, store), ...match })),
      });
    }
    const [first] = bindings;
    return bindings.length === 1 && first.match.kind === 'truthy' && !first.store
      ? { guards: overlayGuards, binding: first.declaration } : undefined;
  }

  function recordRender(state: ReturnType<typeof classifyRender>[number], branch: GuardBranch, element: Element, scope: Scope): void {
    const { own, guards, control, source } = element;
    const ownBranch = own.branches?.indexOf(branch) ?? -1;
    const { binding, match, status } = state;
    const selection = status === 'selection';
    const matches = binding && match ? renderBindings(ts, binding, match, scope.resolveRender).map(({ declaration, field, store }) => ({
      binding: bindingId(ts, relative, declaration, field, store), ...match,
    })) : [];
    if (selection && (!matches.length || ownBranch < 0)) return;
    const conditions = selection ? [...scope.inherited.guards.guards, ...own.guards.slice(0, ownBranch + 1)] : guards;
    const id = stableId([entry.source, source.path, scope.name, status, conditions]);
    const previous = renders.get(id);
    if (previous && (previous.selector || !control)) return;
    renders.set(id, {
      id, ...place, component: scope.name, status, source, selector: control, conditions: [...conditions],
      ...(selection && binding && (match?.kind === 'equals' || match?.kind === 'not-equals')
        ? { label: `${binding.getText()} ${match.kind === 'equals' ? '=' : '≠'} ${match.value}` } : {}),
      ...layout,
      ...(matches.length ? { matches } : {}),
    });
  }

  /** Whether the handler's first effect is known by its event, as it was before the effect itself could be read. */
  function namedByEvent(event: string, handler: ts.Node, actions: Effect[], primary: Effect | undefined,
                        choices: string[] | undefined, { declaredProps }: Element, scope: Scope): boolean {
    const write = primary?.stateEffect;
    if ((write?.storage === 'zustand' && write.storeArguments) || hasAny(primary, ALWAYS_NAMED_BY_EVENT)) return true;
    if (primary?.abortRequest && actions.every(action => action.abortRequest)) return true;
    if (!primary || !WRITES.has(primary.kind) && !hasAny(primary, NAMED_BY_EVENT_WHEN_FORWARDED)) return false;
    const declared = declaredProps.get(event);
    const directBinding = declared && ts.isIdentifier(declared) ? declaration(declared) : undefined;
    const forwarded = directBinding && scope.ownBindings.has(directBinding) && !primary.guards?.length ? write : undefined;
    return !handlerActions(ts, handler, scope.sheets, scope.resolveOwn, isSource, event, { inputChoices: choices, followSetterAliases: false })
      .some(action => !forwarded || isSameState(action.stateEffect, forwarded));
  }

  /** The write that closes what the element shows, when that is what the handler does. */
  function closingWrite(event: string, actions: Effect[], overlay: Overlay | undefined, { branches }: Element,
                        { resolveRender }: Scope): StateEffect | undefined {
    const back = event === 'onBack';
    const closes = overlay && (event === 'onClose' || event === 'onDismiss');
    const controlled: ts.Node[] = back
      ? branches.flatMap(branch => overlayBindings(ts, branch, resolveRender))
        .filter(binding => !binding.store && binding.match.kind === 'truthy').map(binding => binding.declaration)
      : closes ? [overlay.binding] : [];
    const writes = actions.filter(action => action.stateEffect && controlled.includes(action.stateEffect.declaration));
    const [close] = writes;
    if (writes.length !== 1 || close.guards?.length || !close.stateEffect) return undefined;
    const { value, clears } = close.stateEffect;
    return (value.kind === 'literal' && value.value === false) || (back && clears) ? close.stateEffect : undefined;
  }

  function fallbackEffect(kind: string, event: string, handler: ts.Node, actions: Effect[], effects: Effect[],
                          overlay: Overlay | undefined, element: Element, scope: Scope): Effect {
    const closing = closingWrite(event, actions, overlay, element, scope);
    if (closing) {
      return { kind, stateEffect: closing,
        guards: event === 'onBack' ? undefined : overlay?.guards.filter(guard => !element.guards.includes(guard)) };
    }
    const callback = unwrap(ts, handler);
    const body = callback && ts.isArrowFunction(callback) ? unwrap(ts, callback.body) : undefined;
    const only = effects.length === 1 ? effects[0] : undefined;
    const direct = ['onOpen', 'onClose', 'onDismiss', 'onBack'].includes(event) && body && ts.isCallExpression(body) &&
      !body.questionDotToken && only?.stateEffect?.storage === 'local' && !only.guards?.length;
    return { kind, ...(direct ? { stateEffect: only.stateEffect } : { handlerExpression: handler.getText() }) };
  }

  function handlerEffects(event: string, handler: ts.Node, element: Element, scope: Scope, overlay: Overlay | undefined): EventEffect[] {
    const { sheets, resolve, resolveMember } = scope;
    const choices = controlChoices(ts, element.tag, event, element.props, resolve);
    const actions = handlerActions(ts, handler, sheets, resolve, isSource, event,
      { inputChoices: choices, returnedHandler: resolveMember, promise, isQueryRefetch, runtimeEffect, isUseRef });
    const effects = actions.filter(action => action.kind !== 'ref-write' && !action.abortRequest);
    const primary = effects[0] ?? actions[0];
    const fallback = FALLBACK_KINDS.get(event) ?? (isSheet(element.tag) ? 'sheet-action' : undefined);
    const eventKind = fallback ?? 'unknown-effect';
    const named = namedByEvent(event, handler, actions, primary, choices, element, scope);
    const onlyWrites = effects.length > 0 && effects.every(action => action.kind === 'state-write');
    if (!actions.length || (fallback && onlyWrites)) {
      actions.push(fallbackEffect(eventKind, event, handler, [...actions], effects, overlay, element, scope));
    }
    const writesLocalState = actions.some(action => action.stateEffect?.storage === 'local');
    return actions.map(action => {
      if (action === primary && named) return { ...action, event, identityKind: eventKind };
      // Keep the existing local write IDs when a handler also updates a store.
      const write = action.stateEffect;
      const besideLocal = writesLocalState && write?.storage === 'zustand' && (write.computedUpdate || write.storeArguments);
      return { ...action, event, ...(besideLocal ? { identityKind: 'zustand-write' } : {}) };
    });
  }

  function gestureEffects(gesture: ts.Node, { sheets, resolve, resolveMember }: Scope): EventEffect[] {
    return gestures(ts, gesture, resolve).flatMap((builder): EventEffect[] => {
      const kind = `gesture-${builder.kind.toLowerCase()}`;
      const callbacks = builder.callbacks.flatMap(({ event, handler }) =>
        handlerActions(ts, handler, sheets, resolve, isSource, event, { returnedHandler: resolveMember, promise, isQueryRefetch }).map(effect => ({
          ...effect, event: `${kind}:${event}`, guards: [...builder.guards, ...(effect.guards ?? [])],
        })),
      );
      return callbacks.length ? callbacks : [{ kind, event: 'gesture', handlerExpression: builder.expression, guards: builder.guards }];
    });
  }

  function elementEffects(element: Element, scope: Scope, overlay: Overlay | undefined): EventEffect[] {
    const { props } = element;
    const gesture = props.get('gesture');
    return [
      ...(props.has('href') ? [{ kind: 'link', argument: props.get('href'), event: 'href' }] : []),
      ...ACTION_PROPS.flatMap(event => {
        const handler = props.get(event);
        return handler ? handlerEffects(event, handler, element, scope, overlay) : [];
      }),
      ...(gesture ? gestureEffects(gesture, scope) : []),
    ];
  }

  /** The control a person uses for the effect; a header of its own hides the course layout's Back button. */
  function effectControl(effect: EventEffect, { node, props, label }: Element): { control: Selector | null; customHeader: boolean } {
    const target = declaration(node.tagName);
    const courseBack = effect.event === 'onBack' && target && relative(target.getSourceFile().fileName)
      .endsWith('/features/tamil-writing/ui/library/CourseLayout.tsx');
    if (courseBack) {
      const customHeader = props.has('header');
      return { control: customHeader ? null : { strategy: 'text', value: 'Back' }, customHeader };
    }
    const opens = effect.event === 'onOpen' && effect.kind !== 'open';
    return { customHeader: false, control: withTestIdTemplate(ts, label, props) ??
      (opens ? forwardedOpenControl(ts, componentOf(ts, target, declaration), declaration, isSource) : null) };
  }

  function writtenState(write: StateEffect): Interaction['stateEffect'] {
    const zustand = write.storage === 'zustand' ? write : undefined;
    return {
      storage: write.storage, state: write.state, value: write.value, source: location(write.declaration, relative),
      binding: bindingId(ts, relative, write.declaration, write.state, zustand?.store),
      ...(zustand ? { store: zustand.store, operation: zustand.operation,
        ...(zustand.storeArguments ? { storeArguments: zustand.storeArguments } : {}) } : {}),
    };
  }

  function typedHost({ kind, argument: expression }: Effect, { bindings }: Scope): string | undefined {
    const argument = expression && unwrap(ts, expression);
    if (kind !== 'open-url' || !argument) return undefined;
    const binding = ts.isIdentifier(argument) ? declaration(argument) : undefined;
    return externalUrlHost((binding && bindings.get(binding)) ?? argument);
  }

  function recordEffect(effect: EventEffect, element: Element, scope: Scope): void {
    const { tag, props, control, guards, repeated, source } = element;
    const openedKind = effect.kind === 'open-url' ? FALLBACK_KINDS.get(effect.event) ?? 'unknown-effect' : effect.kind;
    const key = [entry.source, source.path, scope.name, tag, control, effect.event, effect.identityKind ?? openedKind];
    const occurrence = occurrences.get(JSON.stringify(key)) ?? 0;
    occurrences.set(JSON.stringify(key), occurrence + 1);
    if (!element.reachable) return;
    const { control: renderedControl, customHeader } = effectControl(effect, element);
    const host = typedHost(effect, scope);
    const template = repeated || Boolean(renderedControl?.expression);
    const identity = [...key, occurrence];
    for (const [index, { destination, mappedRow, conditions: chosen }] of targetAlternatives(ts, effect, scope.resolve, isSource).entries()) {
      const conditions = [...guards, ...(effect.guards ?? []), ...chosen];
      candidates.push({
        id: stableId(index === 0 ? identity : [...identity, mappedRow ? chosen : chosen.map(condition => condition.when)]),
        ...place, component: scope.name, element: tag, action: effect.kind, event: effect.event,
        selector: (mappedRow && mappedSelector(ts, props, mappedRow, scope.resolve)) ?? renderedControl,
        ...layout,
        ...destination, ...(host && destination.targetExpression && !destination.externalHost ? { externalHost: host } : {}),
        resolution: customHeader ? 'unresolved' : resolutionOf(effect, destination.targetExpression, conditions.length > 0 || template),
        conditions, template, source,
        ...details(effect),
        ...(effect.stateEffect ? { stateEffect: writtenState(effect.stateEffect) } : {}),
      });
    }
  }

  function readElement(node: JsxOpening, scope: Scope): void {
    const rendered = elementOf(node, scope);
    const { props, branches, repeated, reachable } = rendered;
    const overlay = reachable ? overlayOf(rendered, scope) : undefined;
    for (const branch of reachable ? branches : []) {
      for (const state of classifyRender(ts, branch)) recordRender(state, branch, rendered, scope);
    }
    const enabled = props.has('disabled') ? [{ expression: props.get('disabled')?.getText() ?? 'true', when: false }] : [];
    const element = { ...rendered, guards: [...rendered.guards, ...enabled] };
    const effects = elementEffects(element, scope, overlay);
    for (const effect of effects) recordEffect(effect, element, scope);
    if (!leavesChildOpen(element.label, effects)) return;
    const child = componentOf(ts, declaration(node.tagName), declaration);
    const supplied = child && node.attributes.properties.some(ts.isJsxSpreadAttribute)
      ? forwardedProps(ts, node, declaration, scope.rests) : { values: props, complete: true };
    scan(child, {
      supplied, guards: { guards: element.guards, branches, repeated }, bindings: scope.bindings, absent: scope.absent, reachable,
    });
  }

  function scan(owner: ts.SignatureDeclaration | null, inherited: Inherited): void {
    if (!owner || active.has(owner) || !isSource(owner)) return;
    active.add(owner);
    const scope = scopeOf(owner, inherited);
    function visit(node: ts.Node): void {
      if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) readElement(node, scope);
      ts.forEachChild(node, visit);
    }
    visit(owner);
    active.delete(owner);
  }

  scan(component, {
    supplied: { values: new Map(), complete: false },
    guards: { guards: entry.entryMode === 'open-drawer' ? [{ expression: 'sidebar is open', when: true }] : [], repeated: false },
    bindings: new Map(), absent: new Set(), reachable: true,
  });
  return candidates;
}

export function buildMap(ts: Compiler, workspace: string, app: string, sources: Sources): InteractionMap {
  const { program, files, layouts, registry, router } = sources;
  const symbols = symbolResolver(ts, program.getTypeChecker());
  const relative = (filename: string) => path.relative(workspace, filename).split(path.sep).join('/');
  const roots = [app, path.join(workspace, 'frontend/libraries')];
  const isSource: SourceFilter = node => roots.some(root => node.getSourceFile().fileName.startsWith(root + path.sep)) &&
    !node.getSourceFile().isDeclarationFile && !relative(node.getSourceFile().fileName).split('/').includes('node_modules');
  const drawerSource = program.getSourceFile(registry);
  const sidebar = drawerEntries(ts, symbols.exported(drawerSource, 'DESTINATIONS'), relative);
  const drawer = componentOf(ts, symbols.exported(drawerSource, 'AppDrawerContent'), symbols.declaration);
  const context = { ...symbols, relative, isSource };
  const renders = new Map<string, RenderBranch>();
  const drawerControls = collectRoute(ts, context, {
    route: null, source: relative(registry), entryMode: 'open-drawer',
  }, drawer, renders);
  const routes: Route[] = [];
  const interactions = [...sidebar, ...drawerControls];
  for (const file of files) {
    const route = routeOf(router, file);
    const component = componentOf(ts, symbols.exported(program.getSourceFile(file), 'default'), symbols.declaration);
    const entry: Route = {
      route, source: relative(file), dynamic: /\[.+?\]/.test(route),
      entryModes: [
        'deep-link',
        ...(sidebar.some(item => item.target === route) ? ['sidebar'] : []),
        ...(drawerControls.some(item => item.target === route && item.action === 'push') ? ['drawer-push'] : []),
      ],
      resolution: component && isSource(component) ? 'resolved' : 'unresolved',
    };
    routes.push(entry);
    interactions.push(...collectRoute(ts, context, entry, component, renders));
  }
  for (const file of layouts) {
    const component = componentOf(ts, symbols.exported(program.getSourceFile(file), 'default'), symbols.declaration);
    interactions.push(...collectRoute(ts, context, { route: null, source: relative(file), entryMode: 'layout' }, component, renders));
  }
  const renderBranches = [...renders.values()];
  return { schema: SCHEMA, routes, interactions, renderBranches, graph: buildGraph(routes, interactions, renderBranches) };
}
