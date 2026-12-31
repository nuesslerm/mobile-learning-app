import type { EditorError, NotANodeReason, Range, SyntaxNode } from '../../../ports/protocol';
import { classify, familyOf } from '../../syntax';
import { lineEndOf, lineStartOf } from '../../syntax/blocks';
import { parentKey } from '../destination';
import { carryPos, frozenLines, linesOf, shiftPrefix } from '../indent';
import { blocksOf, contentEnd, endsLine, type RunInput } from '../model';
import type { Planner, StepOf } from '../plan';
import { statementShapes } from '../verify';

type Refusal = (reason: NotANodeReason, message: string) => { readonly ok: false; readonly error: EditorError };
type Body = { readonly block: SyntaxNode; readonly first: SyntaxNode };

/** The one block of the one compound statement of `run`, and the first statement in it. */
function soleBody({ text, language }: RunInput, run: readonly SyntaxNode[], refuse: Refusal): { readonly ok: true; readonly value: Body } | ReturnType<Refusal> {
  const statements = run.filter((node) => classify(language, node) !== 'comment');
  const compound = statements[0];
  if (statements.length !== 1 || !compound || classify(language, compound) !== 'compound') return refuse('not-unwrappable', 'only one compound statement can be unwrapped');
  const [block, ...others] = blocksOf(language, compound);
  const first = (block?.children ?? []).find((child) => ['simple', 'compound'].includes(classify(language, child)));
  if (others.length > 0 || !block || !first) return refuse('not-unwrappable', 'the statement has no single block of statements to take out');
  if (familyOf(language) === 'braces' && contentEnd(text, compound) !== block.to) return refuse('not-unwrappable', 'something follows the block of the statement');
  return { ok: true, value: { block, first } };
}

/** Where the lines inside `block` are, null when one of them is shared with the header or the closing brace. */
function bodyLines({ text, language }: RunInput, { block, first }: Body, extent: Range): { readonly body: Range; readonly prefix: string } | null {
  const braces = familyOf(language) === 'braces';
  const close = block.to - 1;
  const openLineEnd = lineEndOf(text, block.from);
  const firstLine = lineStartOf(text, first.from);
  const prefix = text.slice(firstLine, first.from);
  const closeLine = braces ? lineStartOf(text, close) : extent.to;
  const bodyShares = firstLine <= lineStartOf(text, block.from) || prefix.trim() !== '' || !endsLine(text.slice(block.from + 1, openLineEnd), language);
  const closerShares = braces && (closeLine <= openLineEnd || text.slice(closeLine, close).trim() !== '' || !endsLine(text.slice(close + 1, lineEndOf(text, close)), language));
  return bodyShares || closerShares ? null : { body: { from: openLineEnd + 1, to: closeLine }, prefix };
}

/**
 * Replaces a compound statement with the whole lines of its one block, one indent unit shallower: the header lines and the closing brace go. A compound with more than one block (an `if`
 * with an `else`, a `try` with its clauses), with something after its block (a `do` loop's condition) or with a body on its header's line is refused.
 */
export const planUnwrap: Planner<StepOf<'unwrapNode'>> = (step, context) => {
  const source = context.locate(step.node, step.expect);
  if (!source.ok) return source;
  const { run, extent, indentPrefix, unterminated, parent } = source.value;
  const { text, root, language } = context.input;
  const [head] = run;
  const tail = run.at(-1);
  const named = head && tail ? { from: head.from, to: contentEnd(text, tail) } : extent;
  const refuse: Refusal = (reason, message) => ({ ok: false, error: { code: 'not-a-node', message, range: named, reason, step: context.step } });

  const sole = soleBody(context.input, run, refuse);
  if (!sole.ok) return sole;
  const { block } = sole.value;
  const inner = bodyLines(context.input, sole.value, extent);
  if (!inner) return refuse('shares-line', 'the block shares a line with its header or its closing brace');
  const { body, prefix } = inner;
  const lines = linesOf(text, body);
  const shifted = shiftPrefix(lines, prefix, indentPrefix, frozenLines(text, root, language));
  const insert = shifted.join('\n') + (unterminated ? '' : '\n');
  return {
    ok: true,
    value: {
      edits: [{ from: extent.from, to: extent.to, insert }],
      landed: { edit: 0, from: 0, to: insert.length },
      expectation: { removed: [extent], writes: { parent: parentKey(language, parent), shapes: statementShapes(language, block.children ?? []) } },
      follow: { range: { from: body.from, to: unterminated && familyOf(language) !== 'braces' ? body.to : body.to - 1 }, offset: carryPos(lines, shifted) },
    },
  };
};
