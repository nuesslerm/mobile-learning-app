import type { Pos, SyntaxNode } from '../../../ports/protocol';
import type { Planner, StepOf } from '../plan';

// a name in the grammars: Lezer's leaves called ...Name, ...Identifier or ...Definition (`VariableName`, `PropertyDefinition`, `FieldIdentifier`); a string, a comment and a keyword are none of them
const NAME_LEAF = /(Name|Identifier|Definition)$/;
const SPELLING = /^[A-Za-z_][A-Za-z0-9_]*$/;

function names(root: SyntaxNode, text: string): SyntaxNode[] {
  const found: SyntaxNode[] = [];
  const visit = (node: SyntaxNode) => {
    if (node.error) return;
    if (!node.children?.length) {
      if (NAME_LEAF.test(node.type) && SPELLING.test(text.slice(node.from, node.to))) found.push(node);
      return;
    }
    node.children.forEach(visit);
  };
  visit(root);
  return found;
}

// the name the position is in; the caret at the end of a name counts when no name starts there
function nameAt(all: readonly SyntaxNode[], pos: Pos): SyntaxNode | undefined {
  return all.find((node) => node.from <= pos && pos < node.to) ?? all.find((node) => node.to === pos);
}

/**
 * Renames the identifier at a position, and every identifier of the document spelled like it, to a new name. A match is a name leaf of the tree, so the same letters in a string or a comment stay
 * and a position that is not on a name is refused: renaming nothing must never rewrite the gaps between tokens.
 */
export const planRename: Planner<StepOf<'renameSymbol'>> = (step, context) => {
  const { text, root } = context.input;
  const all = names(root, text);
  const hit = nameAt(all, step.at);
  if (!hit) return { ok: false, error: { code: 'not-a-node', message: `position ${step.at} is not on a name`, range: { from: step.at, to: step.at }, reason: 'not-an-identifier', step: context.step } };
  const old = text.slice(hit.from, hit.to);
  if (step.expect !== undefined && step.expect !== old) return { ok: false, error: { code: 'text-mismatch', message: `the name at ${step.at} is not the one expected`, step: context.step, expected: step.expect, actual: old } };
  const edits = all.filter((node) => text.slice(node.from, node.to) === old && old !== step.to).map((node) => ({ from: node.from, to: node.to, insert: step.to }));
  return { ok: true, value: { edits, landed: null, expectation: { inline: true } } };
};
