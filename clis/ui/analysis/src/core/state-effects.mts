import type * as ts from 'typescript';
import { constInitializer } from './source.mts';
import type { Compiler, Declaration } from './source.mts';

type StateLiteral = string | number | boolean | null;
export type StateInput = { values: readonly string[]; source?: ts.ParameterDeclaration };
export type StateValue =
  | { kind: 'literal'; value: StateLiteral }
  | { kind: 'input'; choices?: readonly StateLiteral[] }
  | { kind: 'expression' | 'update'; expression: string; choices?: readonly StateLiteral[] };

export type StateEffect = {
  state: string;
  declaration: ts.Node;
  value: StateValue;
  clears?: true;
} & ({ storage: 'local' | 'animated' | 'ref' } | {
  storage: 'zustand'; store: string; operation: string; storeArguments?: readonly string[]; computedUpdate?: true;
});

function stateLiteral(ts: Compiler, argument: ts.Node): StateLiteral | undefined {
  if (ts.isStringLiteralLike(argument)) return argument.text;
  if (ts.isNumericLiteral(argument)) return Number(argument.text);
  switch (argument.kind) {
    case ts.SyntaxKind.TrueKeyword: return true;
    case ts.SyntaxKind.FalseKeyword: return false;
    case ts.SyntaxKind.NullKeyword: return null;
  }
}

function literalChoices(ts: Compiler, expression: ts.Node,
                        input?: (node: ts.Node) => readonly StateLiteral[] | undefined): readonly StateLiteral[] | undefined {
  const node = unparenthesized(ts, expression);
  const single = stateLiteral(ts, node);
  if (single !== undefined) return [single];
  if (!ts.isConditionalExpression(node)) return input?.(node);
  const condition = stateLiteral(ts, unparenthesized(ts, node.condition));
  if (condition !== undefined) return literalChoices(ts, condition ? node.whenTrue : node.whenFalse, input);
  const whenTrue = literalChoices(ts, node.whenTrue, input);
  const whenFalse = literalChoices(ts, node.whenFalse, input);
  return whenTrue && whenFalse ? [...new Set([...whenTrue, ...whenFalse])] : undefined;
}

function argumentValue(ts: Compiler, argument: ts.Node | undefined, declaration?: Declaration, input?: StateInput): StateValue {
  if (!argument) return { kind: 'input', ...(input && !input.source ? { choices: input.values } : {}) };
  const value = stateLiteral(ts, unparenthesized(ts, argument));
  if (value !== undefined) return { kind: 'literal', value };
  const choices = literalChoices(ts, argument, node => input?.source && declaration?.(node) === input.source ? input.values : undefined);
  return {
    kind: ts.isArrowFunction(argument) || ts.isFunctionExpression(argument) ? 'update' : 'expression',
    expression: argument.getText(),
    ...(choices ? { choices } : {}),
  };
}

function stateOf(ts: Compiler, setter: ts.Node | undefined): (ts.BindingElement & { name: ts.Identifier }) | undefined {
  if (!setter || !ts.isBindingElement(setter) || !ts.isArrayBindingPattern(setter.parent)) return;
  const [state, writer] = setter.parent.elements;
  if (writer !== setter || !state || !ts.isBindingElement(state) || !ts.isIdentifier(state.name)) return;
  const owner = setter.parent.parent;
  if (!ts.isVariableDeclaration(owner) || !owner.initializer || !ts.isCallExpression(owner.initializer) ||
      !/(?:^|\.)useState$/.test(owner.initializer.expression.getText())) return;
  return state as ts.BindingElement & { name: ts.Identifier };
}

export function localWrite(ts: Compiler, callee: ts.Node, declaration: Declaration,
                           argument?: ts.Node, input?: StateInput, followAliases = true): StateEffect | undefined {
  let setter = declaration(callee);
  const aliases = new Set<ts.Node>();
  while (followAliases && setter && ts.isIdentifier(setter) && !aliases.has(setter)) {
    aliases.add(setter);
    setter = declaration(setter);
  }
  const state = stateOf(ts, setter);
  if (!state) return;
  const value = argument && unparenthesized(ts, argument);
  const clears = value && ts.isIdentifier(value) && value.text === 'undefined' && !declaration(value);
  return { storage: 'local', state: state.name.text, declaration: state,
    value: argumentValue(ts, argument, declaration, input), ...(clears ? { clears: true } : {}) };
}

export function animatedWrite(ts: Compiler, assignment: ts.BinaryExpression, declaration: Declaration):
  StateEffect | undefined {
  const target = assignment.left;
  if (assignment.operatorToken.kind !== ts.SyntaxKind.EqualsToken || !ts.isPropertyAccessExpression(target) ||
      target.name.text !== 'value') return;
  const binding = declaration(target.expression);
  if (!binding || !ts.isVariableDeclaration(binding) || !ts.isIdentifier(binding.name) || !binding.initializer ||
      !ts.isCallExpression(binding.initializer) || !/(?:^|\.)useSharedValue$/.test(binding.initializer.expression.getText())) return;

  return { storage: 'animated', declaration: binding, state: binding.name.text, value: argumentValue(ts, assignment.right) };
}

export function refWrite(ts: Compiler, assignment: ts.BinaryExpression, declaration: Declaration,
                         isUseRef?: (expression: ts.Expression) => boolean): StateEffect | undefined {
  const target = assignment.left;
  if (assignment.operatorToken.kind !== ts.SyntaxKind.EqualsToken || !ts.isPropertyAccessExpression(target) ||
      target.name.text !== 'current') return;
  const binding = declaration(target.expression);
  const created = constInitializer(ts, binding);
  if (!binding || !ts.isVariableDeclaration(binding) || !ts.isIdentifier(binding.name) ||
      !created || !ts.isCallExpression(created) || !isUseRef?.(created.expression)) return;
  return { storage: 'ref', declaration: binding, state: binding.name.text, value: argumentValue(ts, assignment.right) };
}

function unparenthesized(ts: Compiler, node: ts.Node): ts.Node {
  while (ts.isParenthesizedExpression(node)) node = node.expression;
  return node;
}

function objectReturns(ts: Compiler, node: ts.Node): ts.ObjectLiteralExpression[] {
  const expression = unparenthesized(ts, node);
  if (ts.isObjectLiteralExpression(expression)) return [expression];
  if (!ts.isBlock(expression)) return [];
  const values: ts.ObjectLiteralExpression[] = [];
  function visit(child: ts.Node): void {
    if (ts.isFunctionLike(child)) return;
    if (ts.isReturnStatement(child) && child.expression) {
      const result = unparenthesized(ts, child.expression);
      if (ts.isObjectLiteralExpression(result)) values.push(result);
    }
    ts.forEachChild(child, visit);
  }
  visit(expression);
  return values;
}

function callbacks(ts: Compiler, expression: ts.Node): (ts.ArrowFunction | ts.FunctionExpression)[] {
  const node = unparenthesized(ts, expression);
  if (ts.isArrowFunction(node) || ts.isFunctionExpression(node)) return [node];
  if (ts.isCallExpression(node) && /^(?:persist|immer|devtools|subscribeWithSelector)$/.test(node.expression.getText())) {
    return node.arguments[0] ? callbacks(ts, node.arguments[0]) : [];
  }
  return [];
}

function storeFactory(ts: Compiler, store: ts.VariableDeclaration): ts.CallExpression | undefined {
  const creation = store.initializer;
  if (!creation || !ts.isCallExpression(creation)) return;
  const constructor = ts.isCallExpression(creation.expression) ? creation.expression.expression : creation.expression;
  if (!ts.isIdentifier(constructor)) return;
  const imported = store.getSourceFile().statements.some(statement => {
    if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier) ||
        !/^zustand(?:\/|$)/.test(statement.moduleSpecifier.text)) return false;
    const bindings = statement.importClause?.namedBindings;
    return bindings && ts.isNamedImports(bindings) && bindings.elements.some(element =>
      element.name.text === constructor.text && /^(create|createStore|createWithEqualityFn)$/.test(
        (element.propertyName ?? element.name).text,
      ));
  });
  return imported ? creation : undefined;
}

type StoreOperation = { store: ts.VariableDeclaration; operation: string; fromWholeStore?: true };

function storeNamed(ts: Compiler, expression: ts.Node, declaration: Declaration): ts.VariableDeclaration | undefined {
  const store = declaration(expression);
  return store && ts.isVariableDeclaration(store) ? store : undefined;
}

/** `useStore.getState().operation` */
function operationOfGetState(ts: Compiler, callee: ts.Node, declaration: Declaration): StoreOperation | undefined {
  if (!ts.isPropertyAccessExpression(callee) || !ts.isCallExpression(callee.expression)) return;
  const access = callee.expression.expression;
  if (!ts.isPropertyAccessExpression(access) || access.name.text !== 'getState') return;
  const store = storeNamed(ts, access.expression, declaration);
  return store && { store, operation: callee.name.text };
}

/** `const { operation } = useStore()` */
function destructuredOperation(ts: Compiler, alias: ts.Node, declaration: Declaration): StoreOperation | undefined {
  if (!ts.isBindingElement(alias) || alias.dotDotDotToken || alias.initializer || !ts.isObjectBindingPattern(alias.parent)) return;
  const whole = constInitializer(ts, alias.parent.parent);
  const key = alias.propertyName ?? alias.name;
  if (!whole || !ts.isCallExpression(whole) || whole.arguments.length > 0 ||
      (!ts.isIdentifier(key) && !ts.isStringLiteralLike(key))) return;
  const store = storeNamed(ts, whole.expression, declaration);
  return store && { store, operation: key.text, fromWholeStore: true };
}

/** `const operation = useStore(state => state.operation)` */
function selectedOperation(ts: Compiler, alias: ts.Node, declaration: Declaration): StoreOperation | undefined {
  if (!ts.isVariableDeclaration(alias) || !alias.initializer || !ts.isCallExpression(alias.initializer)) return;
  const selection = alias.initializer.arguments[0];
  if (!selection || !ts.isArrowFunction(selection)) return;
  const selected = unparenthesized(ts, selection.body);
  if (!ts.isPropertyAccessExpression(selected) || selected.expression.getText() !== selection.parameters[0]?.name.getText()) return;
  const store = storeNamed(ts, alias.initializer.expression, declaration);
  return store && { store, operation: selected.name.text };
}

function selectedStoreOperation(ts: Compiler, callee: ts.Node, declaration: Declaration): StoreOperation | undefined {
  const direct = operationOfGetState(ts, callee, declaration);
  if (direct) return direct;
  const alias = declaration(callee);
  return alias && (destructuredOperation(ts, alias, declaration) ?? selectedOperation(ts, alias, declaration));
}

export function zustandRead(ts: Compiler, node: ts.Node, declaration: Declaration):
  { declaration: ts.VariableDeclaration; field: string; store: string } | undefined {
  const selected = selectedStoreOperation(ts, node, declaration);
  if (!selected || !storeFactory(ts, selected.store)) return undefined;
  return { declaration: selected.store, field: selected.operation, store: selected.store.name.getText() };
}

export function zustandWrites(ts: Compiler, callee: ts.Node, declaration: Declaration,
                             arguments_: readonly ts.Node[] = []): StateEffect[] {
  const selected = selectedStoreOperation(ts, callee, declaration);
  if (!selected) return [];
  const { store, operation, fromWholeStore } = selected;
  const factory = storeFactory(ts, store);
  if (!factory?.arguments[0]) return [];
  return callbacks(ts, factory.arguments[0]).flatMap(initializer => {
    const setter = initializer.parameters[0]?.name;
    if (!setter || !ts.isIdentifier(setter)) return [];
    const setterSymbol = declaration(setter);
    if (!setterSymbol) return [];
    return objectReturns(ts, initializer.body).flatMap(initial =>
      initial.properties.filter(ts.isPropertyAssignment).filter(property => property.name.getText() === operation)
        .flatMap(property => callbacks(ts, property.initializer).flatMap(action => {
          const writes: StateEffect[] = [];
          function visit(node: ts.Node): void {
            if (ts.isFunctionLike(node)) return;
            if (ts.isCallExpression(node) && declaration(node.expression) === setterSymbol && node.arguments[0]) {
              const update = node.arguments[0];
              const objects = [...objectReturns(ts, update),
                ...callbacks(ts, update).flatMap(callback => objectReturns(ts, callback.body))];
              for (const result of objects) {
                for (const field of result.properties) {
                  if (!ts.isPropertyAssignment(field) && !ts.isShorthandPropertyAssignment(field)) continue;
                  if (!ts.isIdentifier(field.name) && !ts.isStringLiteralLike(field.name)) continue;
                  const value = ts.isPropertyAssignment(field) ? field.initializer : field.name;
                  const parameter = ts.isIdentifier(value)
                    ? action.parameters.findIndex(candidate => candidate.name.getText() === value.text) : -1;
                  const computedUpdate = ts.isCallExpression(value) &&
                    value.arguments.some(argument => ts.isArrowFunction(argument) || ts.isFunctionExpression(argument));
                  writes.push({
                    storage: 'zustand', store: store.name.getText(), operation, declaration: store,
                    ...(fromWholeStore ? { storeArguments: arguments_.map(argument => argument.getText()) } : {}),
                    ...(computedUpdate ? { computedUpdate: true } : {}),
                    state: field.name.text, value: argumentValue(ts, parameter < 0 ? value : arguments_[parameter]),
                  });
                }
              }
              return;
            }
            ts.forEachChild(node, visit);
          }
          visit(action.body);
          return writes;
        })));
  });
}
