import { cpp } from '@codemirror/lang-cpp';
import { python } from '@codemirror/lang-python';
import { indentUnit } from '@codemirror/language';
import { EditorSelection, EditorState } from '@codemirror/state';
import type { Language } from '@lib/code-editor-api';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { reindentOnTyping } from '../reindentOnTyping';

const type = (doc: string, text: string, { language = 'python', userEvent = 'input.type' }: { language?: Language; userEvent?: string } = {}) => {
  const state = EditorState.create({ doc, selection: EditorSelection.cursor(doc.length), extensions: [language === 'cpp' ? cpp() : python(), indentUnit.of('    '), reindentOnTyping] });
  return state.update(state.replaceSelection(text), { userEvent }).state.doc.toString();
};
const block = 'def f(x):\n    if x:\n        return 1\n        else';

// every reading of the clock is a second later than the last, so any parse with a time limit stops after its first step
function giveNoTimeToParse() {
  let now = Date.now();
  vi.spyOn(Date, 'now').mockImplementation(() => (now += 1_000));
}

afterEach(() => vi.restoreAllMocks());

describe('reindentOnTyping', () => {
  it('given "else" at the depth of the body above it, when a colon is typed, then the line moves out to its if', () => {
    expect(type(block, ':')).toBe(block.replace('        else', '    else:'));
  });

  it('given a device too busy to parse in the time CodeMirror gives a key, when the colon is typed, then the line moves out all the same', () => {
    giveNoTimeToParse();

    expect(type(block, ':')).toBe(block.replace('        else', '    else:'));
  });

  it('given a C++ body, when its closing brace is typed at the depth of the body, then the brace moves out', () => {
    expect(type('int main() {\n    return 0;\n    ', '}', { language: 'cpp' })).toBe('int main() {\n    return 0;\n}');
  });

  it('given text no rule of the language names, or a colon that was pasted, when it lands, then the line stays where it is', () => {
    expect(type('def f(x):\n    if x:\n        x = 1', '0')).toBe('def f(x):\n    if x:\n        x = 10');
    expect(type(block, ':', { userEvent: 'input.paste' })).toBe(`${block}:`);
  });
});
