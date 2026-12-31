import type { EditorError, Language, NotANodeReason, Pos, Range, SyntaxNode } from '../../ports/protocol';
import { classify, errorRanges, familyOf, isDamaged, outline, statementAt, STATEMENT_BLOCK } from '../syntax';
import { lineEndOf, lineStartOf } from '../syntax/blocks';
import { frozenLines } from './indent';

/** What a planner reads: the document's text and its full tree (the outline is derived from it). */
export type RunInput = { readonly text: string; readonly root: SyntaxNode; readonly language: Language };

export type Run = {
  /** the sibling nodes the range names, the comments between them included */
  readonly run: readonly SyntaxNode[];
  /** the block or the root they sit in, and the compound or clause whose block that is (null at the root and in a bare block) */
  readonly parent: SyntaxNode;
  readonly owner: SyntaxNode | null;
  /** where the first node stands among `parent.children` */
  readonly index: number;
  /** whole lines: from the first node's line, or its leading comment lines, to after the newline of the last node's line */
  readonly extent: Range;
  /** the whitespace in front of the first node, as the string it is */
  readonly indentPrefix: string;
  /** the extent ends the document and the document has no final newline */
  readonly unterminated: boolean;
};
export type NotANode = Extract<EditorError, { readonly code: 'not-a-node' }>;
export type Located = { readonly ok: true; readonly value: Run } | { readonly ok: false; readonly error: NotANode };

type Hit = { readonly node: SyntaxNode; readonly parent: SyntaxNode; readonly grandparent: SyntaxNode | null };

const isSpace = (char: string | undefined) => char !== undefined && /\s/.test(char);

// a compound's extent runs on to its trailing newline and a simple statement's does not, so a node ends where its text does
export function contentEnd(text: string, node: SyntaxNode): Pos {
  let end = node.to;
  while (end > node.from && isSpace(text[end - 1])) end -= 1;
  return end;
}

/** The outermost outline node that starts at `pos`, with the two nodes above it. */
function hitAt(language: Language, root: SyntaxNode, pos: Pos): Hit | null {
  const visit = (node: SyntaxNode, above: SyntaxNode | null): Hit | null => {
    for (const child of node.children ?? []) {
      if (child.from === pos && classify(language, child) !== 'error') return { node: child, parent: node, grandparent: above };
      const found = child.from < pos && pos < child.to ? visit(child, node) : null;
      if (found) return found;
    }
    return null;
  };
  return visit(root, null);
}

// what may follow the last statement of a run on its line: nothing, or comments
export function endsLine(rest: string, language: Language): boolean {
  let tail = rest.trim();
  if (language === 'python') return tail === '' || tail.startsWith('#');
  while (tail.startsWith('/*')) {
    const close = tail.indexOf('*/', 2);
    if (close < 0) return false;
    tail = tail.slice(close + 2).trim();
  }
  return tail === '' || tail.startsWith('//');
}

function isCommentLine(rest: string, language: Language): boolean {
  if (language === 'python') return rest.startsWith('#');
  const body = rest.trimEnd();
  return rest.startsWith('//') || (rest.startsWith('/*') && body.endsWith('*/') && body.indexOf('*/') === body.length - 2);
}

type Refusal = { readonly reason: NotANodeReason; readonly message: string };

/** `range` without the whitespace at its two ends. */
function trimmed(text: string, range: Range): Range {
  let { from, to } = range;
  while (from < to && isSpace(text[from])) from += 1;
  while (to > from && isSpace(text[to - 1])) to -= 1;
  return { from, to };
}

type Siblings = { readonly hit: Hit; readonly index: number; readonly run: readonly SyntaxNode[] };

/** The sibling statements that start and end exactly at the ends of `range`. */
function siblingsAt(text: string, language: Language, tree: SyntaxNode, range: Range): Siblings | Refusal {
  const hit = hitAt(language, tree, range.from);
  if (!hit || !['simple', 'compound', 'comment'].includes(classify(language, hit.node))) return { reason: 'no-statement', message: 'the range does not start at a statement' };
  if (!['block', 'root'].includes(classify(language, hit.parent))) return { reason: 'not-in-block', message: 'the statement is not in a block: it is a braceless body or an else-if' };
  const siblings = hit.parent.children ?? [];
  const index = siblings.indexOf(hit.node);
  const last = siblings.findIndex((sibling, at) => at >= index && contentEnd(text, sibling) === range.to);
  if (last < 0) return { reason: 'no-statement', message: 'the range ends inside a statement' };
  const run = siblings.slice(index, last + 1);
  const kinds = run.map((node) => classify(language, node));
  if (kinds.includes('clause') || !kinds.some((one) => one === 'simple' || one === 'compound')) return { reason: 'no-statement', message: 'the range holds no whole statement' };
  return { hit, index, run };
}

/** The start of the comment lines right above `firstLine` at the same indent, `firstLine` when there are none. */
function leadingComments({ text, root, language }: RunInput, firstLine: Pos, indentPrefix: string): Pos {
  const frozen = frozenLines(text, root, language);
  let start = firstLine;
  while (start > 0) {
    const lineAbove = lineStartOf(text, start - 1);
    const rest = text.slice(lineAbove, start - 1);
    if (frozen.has(lineAbove) || !rest.startsWith(indentPrefix) || !isCommentLine(rest.slice(indentPrefix.length), language)) break;
    start = lineAbove;
  }
  return start;
}

/**
 * The whole-line run of sibling statements that `range` names. The range may carry its indentation and its newline. An explicit empty range names nothing; with `caret` (the range is
 * the live selection) an empty one stands for the innermost statement at the caret. Contiguous comment lines right above the first statement, at its indent, belong to the run.
 */
export function locateRun(input: RunInput, range: Range, options: { readonly caret?: boolean } = {}): Located {
  const { text, language } = input;
  const tree = outline(language, input.root);
  const refuse = (reason: NotANodeReason, message: string): Located => ({ ok: false, error: { code: 'not-a-node', message, range, reason } });
  let named = range;
  if (options.caret && range.from === range.to) {
    const statement = statementAt({ language, parsedTo: text.length, root: tree }, range.from);
    if (!statement) return refuse('no-statement', 'there is no statement at the caret');
    named = statement;
  }
  named = trimmed(text, named);
  if (named.from === named.to) return refuse('no-statement', 'the range holds no text');

  const found = siblingsAt(text, language, tree, named);
  if ('reason' in found) return refuse(found.reason, found.message);
  const { hit, index, run } = found;
  const above = hit.grandparent && ['compound', 'clause'].includes(classify(language, hit.grandparent)) ? hit.grandparent : null;
  const unclosed = familyOf(language) === 'braces' && classify(language, hit.parent) === 'block' && text[hit.parent.to - 1] !== '}';
  if (unclosed || isDamaged(hit.parent) || (above !== null && isDamaged(above)) || run.some((node) => errorRanges(node).length > 0)) {
    return refuse('damaged', 'the statement or the block around it has a syntax error');
  }

  const first = run[0] as SyntaxNode;
  const firstLine = lineStartOf(text, first.from);
  const indentPrefix = text.slice(firstLine, first.from);
  if (indentPrefix.trim() !== '' || !endsLine(text.slice(named.to, lineEndOf(text, named.to)), language)) return refuse('shares-line', 'another statement is on the same line');

  const start = classify(language, first) === 'comment' ? firstLine : leadingComments(input, firstLine, indentPrefix);
  const end = lineEndOf(text, named.to);
  return { ok: true, value: { run, parent: hit.parent, owner: above, index, extent: { from: start, to: end < text.length ? end + 1 : end }, indentPrefix, unterminated: end >= text.length } };
}

/** The blocks of a compound statement that hold statements, in order, those of its clauses (`catch`, `finally`) included. A block that holds clauses (a C++ switch body) is not one. */
export function blocksOf(language: Language, compound: SyntaxNode): SyntaxNode[] {
  const holdsStatements = (node: SyntaxNode) => node.type === STATEMENT_BLOCK[language] && !(node.children ?? []).some((child) => classify(language, child) === 'clause');
  return (compound.children ?? []).flatMap((child) => (holdsStatements(child) ? [child] : classify(language, child) === 'clause' ? (child.children ?? []).filter(holdsStatements) : []));
}

export type CompoundHit = { readonly node: SyntaxNode; readonly blocks: readonly SyntaxNode[]; readonly parent: SyntaxNode };
export type LocatedCompound = { readonly ok: true; readonly value: CompoundHit } | { readonly ok: false; readonly error: NotANode };

/** The compound statement `range` names, wherever it stands (an else-if is one), with the blocks it owns. */
export function locateCompound(input: RunInput, range: Range): LocatedCompound {
  const { text, language } = input;
  const refuse = (reason: NotANodeReason, message: string): LocatedCompound => ({ ok: false, error: { code: 'not-a-node', message, range, reason } });
  const { from, to } = trimmed(text, range);
  const hit = from === to ? null : hitAt(language, outline(language, input.root), from);
  if (!hit || classify(language, hit.node) !== 'compound' || contentEnd(text, hit.node) !== to) return refuse('no-statement', 'the range does not name a whole compound statement');
  const blocks = blocksOf(language, hit.node);
  const unclosed = (block: SyntaxNode) => familyOf(language) === 'braces' && text[block.to - 1] !== '}';
  if (isDamaged(hit.node) || blocks.some((block) => isDamaged(block) || unclosed(block))) return refuse('damaged', 'the statement or its block has a syntax error');
  return { ok: true, value: { node: hit.node, blocks, parent: hit.parent } };
}
