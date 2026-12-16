import path from 'node:path';
import type * as ts from 'typescript';
import { buildGraph } from './graph.mts';
import type { InteractionGraph } from './graph.mts';
import { classifyRender, overlayBindings, renderBindings } from './render-states.mts';
import type { RenderBranch } from './render-states.mts';
import type { StateValue } from './state-effects.mts';
import {
  ACTION_PROPS, FALLBACK_KINDS, gestures, guardContext, handlerActions, isSheet, isSkinControl, literal, location, mappedSelector, properties,
  renderedLabel, selector, sheetSetters, stableId, targetAlternatives, unwrap, webHost, withoutValue, withTestIdTemplate,
} from './source.mts';
import type { ClipboardEffect, Compiler, Condition, ConnectionRequest, Declaration, EditorHistory, EditorInsert, Effect, GuardContext, KeyboardDismiss, Props, RouteParams, Selector, ShareRequest, SheetDismiss, SourceFilter } from './source.mts';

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
    runtimeEffect(node: ts.CallExpression | ts.PropertyAccessExpression): Effect | undefined {
      const callee = ts.isCallExpression(node) ? node.expression : node;
      if (!ts.isPropertyAccessExpression(callee)) return;
      const operation = callee.name.text;
      const expression = callee.getText();
      const isReactNative = (name: 'Keyboard' | 'Share') => {
        const imported = checker.getSymbolAtLocation(callee.expression)?.declarations?.[0];
        if (!imported || !ts.isImportSpecifier(imported) || (imported.propertyName ?? imported.name).text !== name) return false;
        const module = imported.parent.parent.parent.moduleSpecifier;
        return ts.isStringLiteral(module) && module.text === 'react-native';
      };
      if (operation === 'dismiss' && isReactNative('Keyboard')) {
        return { kind: 'keyboard-dismiss', keyboardDismiss: { surface: 'native', expression } };
      }
      if (!ts.isCallExpression(node)) return;
      if (operation === 'share' && isReactNative('Share')) {
        return { kind: 'share-request', shareRequest: { expression } };
      }
      const call = node;
      if (operation === 'abort') {
        const standard = checker.getNonNullableType(checker.getTypeAtLocation(callee)).getCallSignatures().some(signature => {
          const method = signature.getDeclaration();
          return ts.isMethodSignature(method) && ts.isInterfaceDeclaration(method.parent) &&
            method.parent.name.text === 'AbortController' &&
            /\/node_modules\/typescript\/lib\/lib\.(?:dom|webworker)\.d\.ts$/.test(method.getSourceFile().fileName);
        });
        if (standard) return { kind: 'abort-request', abortRequest: call.getText() };
      }
      if (operation === 'reconnect') {
        const method = checker.getSymbolAtLocation(callee.name)?.valueDeclaration;
        if (method && ts.isMethodDeclaration(method) && ts.isObjectLiteralExpression(method.parent) &&
            ts.isReturnStatement(method.parent.parent)) {
          const file = method.getSourceFile().fileName;
          const request = { operation, expression: call.getText(), requiresConnection: false };
          if (file.endsWith('/features/coding-agent/src/state/workspaceTabs/browserConnectionStore.ts')) {
            return { kind: 'browser-request', browserRequest: request };
          }
          if (file.endsWith('/features/coding-agent/src/state/workspaceTabs/terminalConnectionStore.ts')) {
            return { kind: 'terminal-request', terminalRequest: request };
          }
        }
      }
      const hasMethodSignature = (interfaceName: string, fileSuffix: string) =>
        checker.getNonNullableType(checker.getTypeAtLocation(callee)).getCallSignatures().some(signature => {
          const member = signature.getDeclaration();
          return ts.isMethodSignature(member) && ts.isInterfaceDeclaration(member.parent) &&
            member.parent.name.text === interfaceName && member.getSourceFile().fileName.endsWith(fileSuffix);
        });
      if (operation === 'open' && call.arguments[0] &&
          hasMethodSignature('ExternalLinksPort', '/features/coding-agent/src/domain/ports.ts')) {
        return { kind: 'open-url', argument: call.arguments[0] };
      }
      const browser = ['history', 'reload', 'navigate', 'text', 'key'].includes(operation);
      const terminal = operation === 'write' || operation === 'resize';
      if (browser || terminal) {
        const confirmed = hasMethodSignature(
          browser ? 'BrowserConnection' : 'TerminalConnection',
          '/features/coding-agent/src/domain/workspaceTabs/tabs.ts',
        );
        const request = { operation, expression: call.getText(), requiresConnection: Boolean(callee.questionDotToken) };
        if (confirmed) return browser ? { kind: 'browser-request', browserRequest: request }
          : { kind: 'terminal-request', terminalRequest: request };
      }
      if (operation === 'getStringAsync' || operation === 'setStringAsync') {
        const imported = checker.getSymbolAtLocation(callee.expression)?.declarations?.[0];
        const module = imported && ts.isNamespaceImport(imported) ? imported.parent.parent.moduleSpecifier : undefined;
        const fromClipboard = checker.getTypeAtLocation(callee).getCallSignatures().some(signature => {
          const member = signature.getDeclaration();
          return member && ts.isFunctionDeclaration(member) &&
            member.getSourceFile().fileName.includes('/node_modules/expo-clipboard/');
        });
        if (fromClipboard || (module && ts.isStringLiteral(module) && module.text === 'expo-clipboard')) {
          return { kind: 'clipboard', clipboardEffect: { operation: operation === 'getStringAsync' ? 'read' : 'write', expression } };
        }
      }
      if (operation !== 'undo' && operation !== 'redo' && operation !== 'insertAtCursor' && operation !== 'blur') return;
      const fromEditorHandle = checker.getNonNullableType(checker.getTypeAtLocation(callee)).getCallSignatures().some(signature => {
        const member = signature.getDeclaration()?.parent;
        if (!member || !ts.isPropertySignature(member) || member.name.getText() !== operation ||
            !member.getSourceFile().fileName.endsWith('/features/leetcode/ui/editor/EditorInput.tsx')) return false;
        for (let cursor: ts.Node | undefined = member.parent; cursor; cursor = cursor.parent) {
          if (ts.isTypeAliasDeclaration(cursor)) return cursor.name.text === 'EditorInputHandle';
        }
        return false;
      });
      if (!fromEditorHandle) return;
      if (operation === 'blur') return { kind: 'keyboard-dismiss', keyboardDismiss: { surface: 'editor', expression } };
      if (operation === 'insertAtCursor') return { kind: 'editor-insert',
        editorInsert: { expression, input: call.arguments[0]?.getText() } };
      return { kind: 'editor-history', editorHistory: { operation, expression } };
    },
    returnedMember(access: ts.PropertyAccessExpression | ts.Identifier, declaration: Declaration) {
      function constant(node: ts.Node | undefined): ts.VariableDeclaration | undefined {
        return node && ts.isVariableDeclaration(node) && ts.isVariableDeclarationList(node.parent) &&
          (node.parent.flags & ts.NodeFlags.Const) ? node : undefined;
      }
      let member: string;
      let initializer: ts.Node | undefined;
      if (ts.isPropertyAccessExpression(access)) {
        member = access.name.text;
        initializer = access.expression;
      } else {
        const binding = declaration(access);
        if (!binding || !ts.isBindingElement(binding) || binding.initializer || binding.dotDotDotToken ||
            !ts.isObjectBindingPattern(binding.parent)) return;
        const name = binding.propertyName ?? binding.name;
        if (!ts.isIdentifier(name) && !ts.isStringLiteral(name)) return;
        member = name.text;
        initializer = constant(binding.parent.parent)?.initializer;
      }
      const seen = new Set<ts.Node>();
      initializer = unwrap(ts, initializer);
      while (initializer && ts.isIdentifier(initializer) && !seen.has(initializer)) {
        seen.add(initializer);
        const binding = declaration(initializer);
        const value = binding && ts.isIdentifier(binding) ? binding : constant(binding)?.initializer;
        if (value && ts.isAsExpression(value) && value.type.getText() === 'const' &&
            ts.isObjectLiteralExpression(value.expression)) return objectMember(value.expression, member);
        initializer = unwrap(ts, value);
      }
      const call = unwrap(ts, initializer);
      if (!call || !ts.isCallExpression(call)) return;
      const factory = declaration(call.expression);
      const implementation = factory && ts.isVariableDeclaration(factory) ? unwrap(ts, factory.initializer) : factory;
      if (!implementation || (!ts.isFunctionDeclaration(implementation) && !ts.isFunctionExpression(implementation) &&
          !ts.isArrowFunction(implementation))) return;
      const body = implementation.body;
      if (!body) return;
      const returns: ts.ReturnStatement[] = [];
      function collect(node: ts.Node): void {
        if (ts.isFunctionLike(node)) return;
        if (ts.isReturnStatement(node)) returns.push(node);
        else ts.forEachChild(node, collect);
      }
      if (ts.isBlock(body)) collect(body);
      const result = unwrap(ts, ts.isBlock(body) ? (returns.length === 1 ? returns[0].expression : undefined) : body);
      if (result && ts.isObjectLiteralExpression(result)) return objectMember(result, member);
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
    if (binding && ts.isVariableDeclaration(binding) && ts.isVariableDeclarationList(binding.parent) &&
        binding.parent.flags & ts.NodeFlags.Const) list = unwrap(ts, binding.initializer);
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
      if (!ts.isVariableDeclaration(binding) || !ts.isVariableDeclarationList(binding.parent) ||
          !(binding.parent.flags & ts.NodeFlags.Const)) return;
      value = unwrap(ts, binding.initializer);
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

function collectRoute(ts: Compiler, context: Context, entry: Entry, component: ts.SignatureDeclaration | null,
                      renders: Map<string, RenderBranch>): Interaction[] {
  const { relative, declaration, returnedMember, promise, isQueryRefetch, runtimeEffect, externalUrlHost, isUseRef, isSource } = context;
  const active = new Set<ts.Node>();
  const candidates: Interaction[] = [];
  const occurrences = new Map<string, number>();

  function scan(owner: ts.SignatureDeclaration | null, supplied: SuppliedProps = { values: new Map(), complete: false },
                inherited: GuardContext = { guards: [], repeated: false },
                parentBindings: ReadonlyMap<ts.Node, ts.Node> = new Map(),
                parentAbsent: ReadonlySet<ts.Node> = new Set(), parentReachable = true): void {
    if (!owner || active.has(owner) || !isSource(owner)) return;
    active.add(owner);
    const ownBindings = new Map<ts.Node, ts.Node>();
    const absent = new Set(parentAbsent);
    const rests = new Map<ts.Node, SuppliedProps>();
    const parameter = owner.parameters[0]?.name;
    const body = 'body' in owner ? owner.body : undefined;
    if (parameter && ts.isIdentifier(parameter) && body &&
        (!ts.isBlock(body) || (body.statements.length === 1 && ts.isReturnStatement(body.statements[0])))) {
      rests.set(owner.parameters[0], supplied);
    }
    if (parameter && ts.isObjectBindingPattern(parameter)) {
      const fields = new Set(parameter.elements.filter(binding => !binding.dotDotDotToken)
        .map(binding => binding.propertyName?.getText() ?? binding.name.getText()));
      for (const binding of parameter.elements) {
        if (binding.dotDotDotToken) {
          rests.set(binding, {
            values: new Map([...supplied.values].filter(([name]) => !fields.has(name))),
            complete: supplied.complete,
          });
          continue;
        }
        const name = binding.propertyName?.getText() ?? binding.name.getText();
        const value = supplied.values.get(name);
        if (value) ownBindings.set(binding, value);
        if (!binding.initializer && (value ? withoutValue(ts, value, declaration) :
          supplied.complete && !supplied.values.has(name))) absent.add(binding);
      }
    }
    const bindings = new Map([...parentBindings, ...ownBindings]);
    const resolveIn = (scope: ReadonlyMap<ts.Node, ts.Node>): Declaration => symbol => {
      const resolved = declaration(symbol);
      return resolved ? scope.get(resolved) ?? resolved : undefined;
    };
    const resolve = resolveIn(bindings);
    const resolveMember = (access: ts.PropertyAccessExpression | ts.Identifier) => returnedMember(access, resolve);
    const resolveRender: Declaration = node =>
      (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node) ? resolveMember(node) : undefined) ?? resolve(node);
    const parentName = owner.parent && 'name' in owner.parent ? (owner.parent as ts.NamedDeclaration).name : undefined;
    const componentName = owner.name?.getText() ?? parentName?.getText() ?? 'anonymous';
    const sheets = sheetSetters(ts, owner);
    const cannotRender = ({ expression, when }: { expression: ts.Expression; when: boolean }) => {
      const guard = unwrap(ts, expression);
      const negated = guard && ts.isPrefixUnaryExpression(guard) && guard.operator === ts.SyntaxKind.ExclamationToken;
      const operand = unwrap(ts, negated ? guard.operand : guard);
      const binding = operand && ts.isIdentifier(operand) ? declaration(operand) : undefined;
      return when !== Boolean(negated) && binding && absent.has(binding);
    };

    function visit(node: ts.Node): void {
      if (ts.isJsxOpeningElement(node) || ts.isJsxSelfClosingElement(node)) {
        const own = guardContext(ts, node, owner);
        const reachable = parentReachable && !own.branches?.some(cannotRender);
        const tag = node.tagName.getText();
        const declaredProps = properties(ts, node);
        const props = new Map([...declaredProps].map(([name, expression]) => {
          const binding = expression && ts.isIdentifier(expression) ? declaration(expression) : undefined;
          return [name, (binding && bindings.get(binding)) ?? expression];
        }));
        const control = selector(ts, props) ?? (props.has("gesture") ? gestureControl(ts, node) : null);
        const label = control ?? renderedLabel(ts, node, resolve);
        const guards = [...inherited.guards, ...own.guards];
        const branches = [...(inherited.branches ?? []), ...(own.branches ?? [])];
        const source = location(node, relative);
        const workspaceOptions = tag === 'WorkspaceOptions' && isSkinControl(ts, node.tagName, tag, declaration);
        let overlay: { guards: Condition[]; binding: ts.Node } | undefined;
        if (reachable && (isSheet(tag) || tag.endsWith('Viewer') || workspaceOptions)) {
          const visibility = unwrap(ts, props.get('open') ?? props.get('visible'));
          const controlled = visibility ? overlayBindings(ts, { expression: visibility as ts.Expression, when: true }, resolveRender) : [];
          const overlayGuards = visibility && visibility.kind !== ts.SyntaxKind.TrueKeyword
            ? [...guards, { expression: visibility.getText(), when: true }] : guards;
          const visibilityBindings = controlled.length ? controlled
            : (own.branches ?? []).flatMap(branch => overlayBindings(ts, branch, resolveRender));
          if (visibilityBindings.length === 1 && visibilityBindings[0].match.kind === 'truthy' && !visibilityBindings[0].store) {
            overlay = { guards: overlayGuards, binding: visibilityBindings[0].declaration };
          }
          const matches = visibilityBindings
            .map(({ declaration, field, store, match }) => ({ binding: bindingId(ts, relative, declaration, field, store), ...match }));
          if (matches.length) {
            const id = stableId([entry.source, source.path, componentName, tag, control, 'overlay', overlayGuards]);
            renders.set(id, {
              id, route: entry.route, entryMode: entry.entryMode ?? null, status: 'overlay', label: tag, source,
              selector: control, conditions: [...overlayGuards],
              ...(entry.entryMode === 'layout' ? { layout: entry.source } : {}),
              matches,
            });
          }
        }
        for (const branch of reachable ? branches : []) {
          for (const state of classifyRender(ts, branch)) {
            const ownBranch = own.branches?.indexOf(branch) ?? -1;
            const { binding, match } = state;
            const matches = binding && match ? renderBindings(ts, binding, match, resolveRender).map(({ declaration, field, store }) => ({
              binding: bindingId(ts, relative, declaration, field, store), ...match,
            })) : [];
            if (state.status === 'selection' && (!matches.length || ownBranch < 0)) continue;
            const conditions = state.status === 'selection'
              ? [...inherited.guards, ...own.guards.slice(0, ownBranch + 1)] : guards;
            const id = stableId([entry.source, source.path, componentName, state.status, conditions]);
            const candidate: RenderBranch = {
              id, route: entry.route, entryMode: entry.entryMode ?? null, status: state.status, source,
              selector: control, conditions: [...conditions],
              ...(state.status === 'selection' && binding && (match?.kind === 'equals' || match?.kind === 'not-equals')
                ? { label: `${binding.getText()} ${match.kind === 'equals' ? '=' : '≠'} ${match.value}` } : {}),
              ...(entry.entryMode === 'layout' ? { layout: entry.source } : {}),
              ...(matches.length ? { matches } : {}),
            };
            const previous = renders.get(id);
            if (!previous || (!previous.selector && control)) renders.set(id, candidate);
          }
        }
        const repeated = inherited.repeated || own.repeated;
        const disabled = props.get('disabled');
        if (props.has('disabled')) {
          guards.push({ expression: disabled?.getText() ?? 'true', when: false });
        }
        const effects: (Effect & { event: string; identityKind?: string })[] = [];
        if (props.has('href')) effects.push({ kind: 'link', argument: props.get('href'), event: 'href' });
        for (const event of ACTION_PROPS) {
          const handler = props.get(event);
          if (!handler) continue;
          const choices = controlChoices(ts, tag, event, props, resolve);
          const actions = handlerActions(ts, handler, sheets, resolve, isSource, event,
            { inputChoices: choices, returnedHandler: resolveMember, promise, isQueryRefetch, runtimeEffect, isUseRef });
          const effectsWithoutRefs = actions.filter(action => action.kind !== 'ref-write' && !action.abortRequest);
          const primary = effectsWithoutRefs[0] ?? actions[0];
          const fallback = FALLBACK_KINDS.get(event);
          const existingFallback = fallback ?? (isSheet(tag) ? 'sheet-action' : undefined);
          const firstWrite = primary?.stateEffect;
          const declaredHandler = declaredProps.get(event);
          const directBinding = declaredHandler && ts.isIdentifier(declaredHandler) ? declaration(declaredHandler) : undefined;
          const forwardedWrite = directBinding && ownBindings.has(directBinding) && !primary?.guards?.length
            ? firstWrite : undefined;
          const promotesFallback = (firstWrite?.storage === 'zustand' && firstWrite.storeArguments) ||
            primary?.sheetDismiss || primary?.afterRouteGate || primary?.fromParentDrawer ||
            primary?.shareRequest || primary?.routeParams ||
            (actions.every(action => action.abortRequest) && primary?.abortRequest) ||
            primary?.fromSelectionInput || primary?.afterOptionalHandler ||
            (primary?.kind === 'state-write' || primary?.kind === 'ref-write' || primary?.queryRefetch || primary?.editorHistory ||
             primary?.clipboardEffect || primary?.editorInsert || primary?.keyboardDismiss ||
             primary?.browserRequest || primary?.terminalRequest || primary?.afterPromise) &&
            !handlerActions(ts, handler, sheets, resolveIn(ownBindings), isSource, event,
              { inputChoices: choices, followSetterAliases: false }).some(action =>
                !forwardedWrite || action.stateEffect?.declaration === forwardedWrite.declaration &&
                action.stateEffect.state === forwardedWrite.state);
          if (!actions.length || (existingFallback && effectsWithoutRefs.length && effectsWithoutRefs.every(action => action.kind === 'state-write'))) {
            const callback = unwrap(ts, handler);
            const body = callback && ts.isArrowFunction(callback) ? unwrap(ts, callback.body) : undefined;
            const write = effectsWithoutRefs.length === 1 ? effectsWithoutRefs[0].stateEffect : undefined;
            const directStateWrite = (event === 'onOpen' || event === 'onClose' || event === 'onDismiss' || event === 'onBack') &&
              body && ts.isCallExpression(body) && !body.questionDotToken &&
              write?.storage === 'local' && !effectsWithoutRefs[0]?.guards?.length;
            const controlled = event === 'onBack'
              ? branches.flatMap(branch => overlayBindings(ts, branch, resolveRender))
                .filter(binding => !binding.store && binding.match.kind === 'truthy').map(binding => binding.declaration)
              : overlay && (event === 'onClose' || event === 'onDismiss') ? [overlay.binding] : [];
            const visibilityWrites = actions.filter(action => action.stateEffect && controlled.includes(action.stateEffect.declaration));
            const [close] = visibilityWrites;
            const closed = visibilityWrites.length === 1 && !close.guards?.length &&
              (close.stateEffect?.value.kind === 'literal' && close.stateEffect.value.value === false ||
                event === 'onBack' && close.stateEffect?.clears);
            actions.push({ kind: existingFallback ?? 'unknown-effect',
              ...(closed ? { stateEffect: close.stateEffect,
                  guards: event === 'onBack' ? undefined : overlay?.guards.filter(guard => !guards.includes(guard)) }
                : directStateWrite ? { stateEffect: write } : { handlerExpression: handler.getText() }),
            });
          }
          const writesLocalState = actions.some(action => action.stateEffect?.storage === 'local');
          // Keep the existing local write IDs when a handler also updates a store.
          effects.push(...actions.map(action => ({
            ...action, event,
            ...(action === primary && promotesFallback ? { identityKind: existingFallback ?? 'unknown-effect' }
              : writesLocalState && action.stateEffect?.storage === 'zustand' &&
                (action.stateEffect.computedUpdate || action.stateEffect.storeArguments) ? { identityKind: 'zustand-write' } : {}),
          })));
        }

        const gesture = props.get('gesture');
        if (gesture) {
          for (const builder of gestures(ts, gesture, resolve)) {
            const gestureKind = `gesture-${builder.kind.toLowerCase()}`;
            const callbacks = builder.callbacks.flatMap(({ event, handler }) =>
              handlerActions(ts, handler, sheets, resolve, isSource, event, { returnedHandler: resolveMember, promise, isQueryRefetch }).map(effect => ({
                ...effect, event: `${gestureKind}:${event}`, guards: [...builder.guards, ...(effect.guards ?? [])],
              })),
            );
            effects.push(...(callbacks.length ? callbacks : [{
              kind: gestureKind, event: 'gesture', handlerExpression: builder.expression, guards: builder.guards,
            }]));
          }
        }

        for (const effect of effects) {
          const identityKind = effect.identityKind ??
            (effect.kind === 'open-url' ? FALLBACK_KINDS.get(effect.event) ?? 'unknown-effect' : effect.kind);
          const key = [entry.source, source.path, componentName, tag, control, effect.event, identityKind];
          const occurrence = occurrences.get(JSON.stringify(key)) ?? 0;
          occurrences.set(JSON.stringify(key), occurrence + 1);
          if (!reachable) continue;
          const layout = effect.event === 'onBack' && declaration(node.tagName);
          const courseBack = layout && relative(layout.getSourceFile().fileName)
            .endsWith('/features/tamil-writing/ui/library/CourseLayout.tsx');
          const customHeader = courseBack && props.has('header');
          const renderedControl: Selector | null = courseBack
            ? (customHeader ? null : { strategy: 'text', value: 'Back' })
            : withTestIdTemplate(ts, label, props) ?? (effect.event === 'onOpen' && effect.kind !== 'open'
              ? forwardedOpenControl(ts, componentOf(ts, declaration(node.tagName), declaration), declaration, isSource)
              : null);
          const write = effect.stateEffect;
          const stateSource = write && location(write.declaration, relative);
          const stateEffect = write && stateSource && {
            storage: write.storage, state: write.state, value: write.value, source: stateSource,
            binding: bindingId(ts, relative, write.declaration, write.state, write.storage === 'zustand' ? write.store : undefined),
            ...(write.storage === 'zustand' ? { store: write.store, operation: write.operation,
              ...(write.storeArguments ? { storeArguments: write.storeArguments } : {}) } : {}),
          };
          const argument = effect.argument && unwrap(ts, effect.argument);
          const binding = argument && ts.isIdentifier(argument) ? declaration(argument) : undefined;
          const input = (binding && bindings.get(binding)) ?? argument;
          const typedHost = effect.kind === 'open-url' && input ? externalUrlHost(input) : undefined;
          for (const [index, alternative] of targetAlternatives(ts, effect, resolve, isSource).entries()) {
            const { destination } = alternative;
            const controlForTarget = alternative.mappedRow ? mappedSelector(ts, props, alternative.mappedRow, resolve) ?? renderedControl
              : renderedControl;
            const conditions = [...guards, ...(effect.guards ?? []), ...alternative.conditions];
            const status = effect.handlerExpression || destination.targetExpression || customHeader ? 'unresolved'
              : conditions.length || repeated || renderedControl?.expression || effect.editorHistory ||
                effect.clipboardEffect || effect.editorInsert || effect.keyboardDismiss || effect.shareRequest ||
                effect.routeParams || effect.browserRequest || effect.terminalRequest || effect.sheetDismiss ||
                effect.abortRequest ? 'conditional' : 'resolved';
            const identity = [...key, occurrence];
            const id = stableId(index === 0 ? identity : [...identity, alternative.mappedRow ? alternative.conditions
              : alternative.conditions.map(condition => condition.when)]);
            candidates.push({
              id, route: entry.route, entryMode: entry.entryMode ?? null, component: componentName,
              element: tag, action: effect.kind, event: effect.event, selector: controlForTarget,
              ...(entry.entryMode === 'layout' ? { layout: entry.source } : {}),
              ...destination, ...(typedHost && destination.targetExpression && !destination.externalHost ? { externalHost: typedHost } : {}),
              resolution: status, conditions,
              template: repeated || Boolean(renderedControl?.expression), source,
              ...(effect.handlerExpression ? { handlerExpression: effect.handlerExpression } : {}),
              ...(effect.queryRefetch ? { queryRefetch: effect.queryRefetch } : {}),
              ...(effect.editorHistory ? { editorHistory: effect.editorHistory } : {}),
              ...(effect.clipboardEffect ? { clipboardEffect: effect.clipboardEffect } : {}),
              ...(effect.editorInsert ? { editorInsert: effect.editorInsert } : {}),
              ...(effect.keyboardDismiss ? { keyboardDismiss: effect.keyboardDismiss } : {}),
              ...(effect.shareRequest ? { shareRequest: effect.shareRequest } : {}),
              ...(effect.routeParams ? { routeParams: effect.routeParams } : {}),
              ...(effect.browserRequest ? { browserRequest: effect.browserRequest } : {}),
              ...(effect.terminalRequest ? { terminalRequest: effect.terminalRequest } : {}),
              ...(effect.sheetDismiss ? { sheetDismiss: effect.sheetDismiss } : {}),
              ...(effect.abortRequest ? { abortRequest: effect.abortRequest } : {}),
              ...(stateEffect ? { stateEffect } : {}),
            });
          }
        }
        const forwardsBack = !label && effects.every(effect => effect.event === "onBack");
        if (forwardsBack || !effects.some(effect => effect.kind !== "state-write" && effect.kind !== "ref-write" && effect.kind !== "unknown-effect" && !effect.queryRefetch &&
                          !effect.editorHistory && !effect.clipboardEffect && !effect.editorInsert && !effect.keyboardDismiss &&
                          !effect.browserRequest && !effect.terminalRequest && !effect.sheetDismiss && !effect.abortRequest &&
                          !effect.kind.startsWith("gesture-") && !effect.afterPromise)) {
          const child = componentOf(ts, declaration(node.tagName), declaration);
          const forwarded = child && node.attributes.properties.some(ts.isJsxSpreadAttribute)
            ? forwardedProps(ts, node, declaration, rests) : { values: props, complete: true };
          scan(child, forwarded, { guards, branches, repeated }, bindings, absent, reachable);
        }
      }
      ts.forEachChild(node, visit);
    }
    visit(owner);
    active.delete(owner);
  }
  const guards = entry.entryMode === 'open-drawer' ? [{ expression: 'sidebar is open', when: true }] : [];
  scan(component, undefined, { guards, repeated: false });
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
