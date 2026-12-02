import { familyOf } from '../../syntax';
import { parentKey } from '../destination';
import { frozenLines, linesOf, shiftPrefix } from '../indent';
import type { Planner, StepOf } from '../plan';
import { statementShapes } from '../verify';

/**
 * Turns the whole lines of a run into a local function and calls it where the run was: `def name():` in Python, `function name() {` in JavaScript and `auto name = [&]() {` in C++, one indent
 * unit deeper, followed by the call at the run's own indent. The function sits where the run did, so it still reads the names around it. The result must be that function and that call, in the
 * place the run was.
 */
export const planExtract: Planner<StepOf<'extractNode'>> = (step, context) => {
  const source = context.locate(step.node, step.expect);
  if (!source.ok) return source;
  const { run, extent, indentPrefix, unterminated, parent } = source.value;
  const { text, root, language } = context.input;
  const indent = familyOf(language) === 'indent';
  const inner = indentPrefix + context.indentUnit;
  const body = shiftPrefix(linesOf(text, extent), indentPrefix, inner, frozenLines(text, root, language));
  const opener = indent ? `${indentPrefix}def ${step.name}():` : language === 'cpp' ? `${indentPrefix}auto ${step.name} = [&]() {` : `${indentPrefix}function ${step.name}() {`;
  const closer = indent ? [] : [`${indentPrefix}${language === 'cpp' ? '};' : '}'}`];
  const call = `${indentPrefix}${step.name}()${indent ? '' : ';'}`;
  const insert = [opener, ...body, ...closer, call].join('\n') + (unterminated ? '' : '\n');
  // a lambda is a declaration to the C++ grammar, not a compound statement: its shape is the one statement
  const defined = language === 'cpp' ? { is: 'simple' } : { is: 'compound', children: [{ is: 'block', children: statementShapes(language, run) }] };
  return {
    ok: true,
    value: {
      edits: [{ from: extent.from, to: extent.to, insert }],
      landed: { edit: 0, from: 0, to: insert.length },
      expectation: { removed: [extent], writes: { parent: parentKey(language, parent), shapes: [defined, { is: 'simple' }] } },
    },
  };
};
