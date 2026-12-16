import type * as ts from 'typescript';
import { literal, unwrap } from './source.mts';
import type { Compiler, Condition, Declaration, GuardBranch, Selector, location } from './source.mts';
import { zustandRead } from './state-effects.mts';

export type RenderStatus = 'loading' | 'empty' | 'error' | 'success' | 'overlay' | 'selection';
export type RenderMatch = { kind: 'equals' | 'not-equals'; value: string } | { kind: 'truthy' | 'falsy' };
export type BoundRenderMatch = RenderMatch & { binding: string };
export type RenderBranch = {
  id: string;
  route: string | null;
  entryMode: string | null;
  layout?: string;
  status: RenderStatus;
  label?: string;
  source: ReturnType<typeof location>;
  selector: Selector | null;
  conditions: Condition[];
  matches?: BoundRenderMatch[];
};

type StatusGuard = {
  status: RenderStatus;
  binding?: ts.Node;
  match?: RenderMatch;
};

const VALUES: ReadonlyMap<string, RenderStatus> = new Map([
  ['loading', 'loading'], ['fetching', 'loading'], ['pending', 'loading'],
  ['empty', 'empty'], ['no-results', 'empty'],
  ['error', 'error'], ['failed', 'error'], ['failure', 'error'], ['unreachable', 'error'],
  ['success', 'success'], ['succeeded', 'success'], ['complete', 'success'], ['ready', 'success'],
]);

function flag(ts: Compiler, binding: ts.Node): RenderStatus | undefined {
  const name = ts.isIdentifier(binding) ? binding.text : ts.isPropertyAccessExpression(binding) ? binding.name.text : '';
  if (/(?:^|[a-z])(?:Loading|Fetching)$/.test(name) || /^(loading|fetching)$/.test(name)) return 'loading';
  if (/^(isEmpty|showEmpty|noResults|empty)$/.test(name)) return 'empty';
  if (/^(error|failed)$|(?:Error|Failed)$/.test(name)) return 'error';
  if (/^(isSuccess|showSuccess|succeeded|completed)$/.test(name)) return 'success';
}

function statusOperand(ts: Compiler, node: ts.Node): boolean {
  const name = ts.isIdentifier(node) ? node.text : ts.isPropertyAccessExpression(node) ? node.name.text : '';
  return /(?:^|[a-z])(?:Status|Phase|Stage)$/.test(name) || /^(status|phase|stage)$/.test(name);
}

function lengthOperand(ts: Compiler, node: ts.Node): boolean {
  return ts.isPropertyAccessExpression(node) && node.name.text === 'length';
}

export function classifyRender(ts: Compiler, branch: GuardBranch): StatusGuard[] {
  const { when } = branch;
  const expression = unwrap(ts, branch.expression);
  if (!expression) return [];
  if (ts.isPrefixUnaryExpression(expression) && expression.operator === ts.SyntaxKind.ExclamationToken) {
    return classifyRender(ts, { expression: expression.operand, when: !when });
  }
  if (ts.isBinaryExpression(expression)) {
    const { left, operatorToken, right } = expression;
    if ((operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken && when) ||
        (operatorToken.kind === ts.SyntaxKind.BarBarToken && !when)) {
      return [
        ...classifyRender(ts, { expression: left, when }),
        ...classifyRender(ts, { expression: right, when }),
      ];
    }
    if (operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken ||
        operatorToken.kind === ts.SyntaxKind.BarBarToken) {
      return [left, right].flatMap(operand => classifyRender(ts, { expression: operand, when }))
        .filter(match => match.status === 'selection');
    }
    const equal = operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken ||
      operatorToken.kind === ts.SyntaxKind.EqualsEqualsToken;
    const unequal = operatorToken.kind === ts.SyntaxKind.ExclamationEqualsEqualsToken ||
      operatorToken.kind === ts.SyntaxKind.ExclamationEqualsToken;
    if (!equal && !unequal) return [];
    const matchesValue = equal === when;
    const strict = operatorToken.kind === ts.SyntaxKind.EqualsEqualsEqualsToken ||
      operatorToken.kind === ts.SyntaxKind.ExclamationEqualsEqualsToken;
    for (const [binding, value] of [[left, right], [right, left]]) {
      if (matchesValue && lengthOperand(ts, binding) && ts.isNumericLiteral(value) && Number(value.text) === 0) {
        return [{ status: 'empty' }];
      }
      const text = literal(ts, value);
      const status = text && statusOperand(ts, binding) && VALUES.get(text);
      if (matchesValue && status && text) return [{ status, binding, match: { kind: 'equals', value: text } }];
      if (strict && text !== null && (ts.isIdentifier(binding) || ts.isPropertyAccessExpression(binding))) {
        return [{ status: 'selection', binding, match: { kind: matchesValue ? 'equals' : 'not-equals', value: text } }];
      }
    }
    return [];
  }
  if (!when && lengthOperand(ts, expression)) return [{ status: 'empty' }];
  const status = when && flag(ts, expression);
  return status ? [{ status, binding: expression, match: { kind: 'truthy' } }] : [];
}
type StateBinding = { declaration: ts.BindingElement | ts.VariableDeclaration; field: string; store?: string };

export function overlayBindings(ts: Compiler, branch: GuardBranch, declaration: Declaration):
  (StateBinding & { match: RenderMatch })[] {
  const { when } = branch;
  const expression = unwrap(ts, branch.expression);
  if (!expression) return [];
  if (ts.isPrefixUnaryExpression(expression) && expression.operator === ts.SyntaxKind.ExclamationToken) {
    return overlayBindings(ts, { expression: expression.operand, when: !when }, declaration);
  }
  if (ts.isBinaryExpression(expression) && (
    (when && expression.operatorToken.kind === ts.SyntaxKind.AmpersandAmpersandToken) ||
    (!when && expression.operatorToken.kind === ts.SyntaxKind.BarBarToken)
  )) {
    return [expression.left, expression.right].flatMap(operand =>
      overlayBindings(ts, { expression: operand, when }, declaration));
  }
  const match: RenderMatch = { kind: when ? 'truthy' : 'falsy' };
  return renderBindings(ts, expression, match, declaration).map(binding => ({ ...binding, match }));
}

export function renderBindings(ts: Compiler, expression: ts.Node, match: RenderMatch,
                               declaration: Declaration, seen = new Set<ts.Node>()): StateBinding[] {
  const node = unwrap(ts, expression);
  if (!node || seen.has(node)) return [];
  const visited = new Set([...seen, node]);
  if (ts.isBinaryExpression(node) && match.kind === 'truthy' &&
      node.operatorToken.kind === ts.SyntaxKind.BarBarToken) {
    return [
      ...renderBindings(ts, node.left, match, declaration, visited),
      ...renderBindings(ts, node.right, match, declaration, visited),
    ];
  }
  if (!ts.isIdentifier(node) && !ts.isPropertyAccessExpression(node)) return [];
  const selected = zustandRead(ts, node, declaration);
  if (selected) return [selected];
  const binding = declaration(node);
  if (!binding) return [];
  if (ts.isBindingElement(binding) && ts.isArrayBindingPattern(binding.parent)) {
    const owner = binding.parent.parent;
    if (binding.parent.elements[0] === binding && ts.isVariableDeclaration(owner) && owner.initializer &&
        ts.isCallExpression(owner.initializer) && /(?:^|\.)useState$/.test(owner.initializer.expression.getText())) {
      return [{ declaration: binding, field: binding.name.getText() }];
    }
  }
  if (ts.isVariableDeclaration(binding) && binding.initializer) {
    return renderBindings(ts, binding.initializer, match, declaration, visited);
  }
  return renderBindings(ts, binding, match, declaration, visited);
}
