import { ensureSyntaxTree, getIndentation, indentString } from '@codemirror/language';
import { EditorState } from '@codemirror/state';

const LONGEST_LINE_START = 200;

/**
 * Moves a line to its depth when the typed text completes what the language dedents on, such as "else:". CodeMirror's `indentOnInput`
 * gives the parse 20 ms and leaves the line alone when a busy device needs longer; this one finishes the parse up to the caret.
 */
export const reindentOnTyping = EditorState.transactionFilter.of((tr) => {
  if (!tr.docChanged || !(tr.isUserEvent('input.type') || tr.isUserEvent('input.complete'))) return tr;
  const { head } = tr.newSelection.main;
  const line = tr.newDoc.lineAt(head);
  if (head - line.from > LONGEST_LINE_START) return tr;
  const start = tr.newDoc.sliceString(line.from, head);
  const rules = tr.startState.languageDataAt<RegExp>('indentOnInput', tr.startState.selection.main.head);
  if (!rules.some((rule) => rule.test(start))) return tr;

  ensureSyntaxTree(tr.state, head, Number.POSITIVE_INFINITY);
  // a state shows the tree it was made with, so the finished one needs a new state
  const parsed = tr.state.update({}).state;
  const depth = getIndentation(parsed, line.from);
  if (depth === null) return tr;
  const current = /^\s*/.exec(line.text)?.[0] ?? '';
  const indent = indentString(parsed, depth);
  return current === indent ? tr : [tr, { changes: { from: line.from, to: line.from + current.length, insert: indent }, sequential: true }];
});
