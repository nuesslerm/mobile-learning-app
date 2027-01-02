import type ts from 'typescript';
import type { Compiler, Selector } from './source.mts';

/** The scenario every feature is in when the launch names none. */
export const READY = 'ready';
/** What to open for a state: an address under a scenario, then taps. */
export type Opening = { scenario: string; at: string | null; tap: { strategy: Selector['strategy']; value: string }[] };
export type Claims = ReadonlyMap<string, Opening>;
export type ScenarioSource = { feature: string; path: string; text: string };

/** The states that the features' `featureScenarios(key, { name: { states } })` calls name, each with its opening. */
export function readClaims(ts: Compiler, sources: ScenarioSource[]): Claims {
  const claims = new Map<string, Opening>();
  for (const { feature, path, text } of sources) {
    const file = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
    const constants = new Map(file.statements.filter(ts.isVariableStatement).flatMap(({ declarationList }) => declarationList.declarations)
      .flatMap(({ name, initializer }) => ts.isIdentifier(name) && initializer ? [[name.text, initializer] as const] : []));

    const unreadable = (node: ts.Node, expected: string): never => {
      const { line } = file.getLineAndCharacterOfPosition(node.getStart());
      throw new Error(`${path}:${line + 1}: wf ui reads scenarios from the source, so this must be ${expected}`);
    };
    const resolved = (node: ts.Expression): ts.Expression => {
      if (ts.isAsExpression(node) || ts.isSatisfiesExpression(node) || ts.isParenthesizedExpression(node)) return resolved(node.expression);
      const constant = ts.isIdentifier(node) ? constants.get(node.text) : undefined;
      return constant ? resolved(constant) : node;
    };
    const string = (node: ts.Expression): string => {
      const value = resolved(node);
      return ts.isStringLiteralLike(value) ? value.text : unreadable(node, 'a string literal');
    };
    const fields = (node: ts.Expression): Map<string, ts.Expression> => {
      const value = resolved(node);
      if (!ts.isObjectLiteralExpression(value)) return unreadable(node, 'an object literal');
      return new Map(value.properties.flatMap(property => {
        if (ts.isSpreadAssignment(property)) return [...fields(property.expression)];
        return ts.isPropertyAssignment(property) && !ts.isComputedPropertyName(property.name)
          ? [[property.name.text, property.initializer] as const] : unreadable(property, 'a plain property');
      }));
    };
    const tap = (node: ts.Expression): Opening['tap'][number] => {
      const value = resolved(node);
      if (!ts.isObjectLiteralExpression(value)) return { strategy: 'id', value: string(value) };
      return { strategy: 'text', value: string(fields(value).get('text') ?? unreadable(node, 'a test id or a text')) };
    };
    const taps = (node: ts.Expression): Opening['tap'] => {
      const value = resolved(node);
      return ts.isArrayLiteralExpression(value) ? value.elements.map(tap) : unreadable(node, 'an array literal');
    };

    const calls = [...constants.values()].filter(ts.isCallExpression)
      .filter(({ expression }) => ts.isIdentifier(expression) && expression.text === 'featureScenarios');
    if (calls.length !== 1) throw new Error(`${path} must hold one featureScenarios call, and holds ${calls.length}`);
    for (const [name, scenario] of fields(calls[0].arguments[1])) {
      const states = fields(scenario).get('states') ?? unreadable(scenario, 'a scenario with its states');
      for (const [state, opening] of fields(states)) {
        const launch = name === READY ? READY : `${feature}.${name}`;
        const earlier = claims.get(state);
        if (earlier) throw new Error(`Two scenarios provide ${state}: ${earlier.scenario} and ${launch}`);
        const how = fields(opening);
        const [at, steps] = [how.get('at'), how.get('tap')];
        claims.set(state, { scenario: launch, at: at ? string(at) : null, tap: steps ? taps(steps) : [] });
      }
    }
  }
  return claims;
}
