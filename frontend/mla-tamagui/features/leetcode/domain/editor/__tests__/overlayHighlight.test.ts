import { describe, expect, it } from 'vitest';

import { gutterNumbers, highlightForOverlay, type OverlayToken } from '../overlayHighlight';

const joined = (tokens: OverlayToken[]) => tokens.map((token) => token.text).join('');
const kindOf = (tokens: OverlayToken[], text: string) => tokens.find((token) => token.text === text)?.kind;
/** Plain text runs together with the spaces around it, so a plain word is found inside its run. */
const plain = (tokens: OverlayToken[], word: string) => tokens.some((token) => token.kind === 'text' && token.text.includes(word));

describe('the startup overlay highlighting', () => {
  it('given Python source, when it is cut into pieces, then the pieces joined are the source again', () => {
    const source = 'class Solution:\n    def twoSum(self, nums: List[int], target: int) -> List[int]:\n        # find it\n        return "x"  \n';
    expect(joined(highlightForOverlay(source, 'python'))).toBe(source);
  });

  it('given a Python class and a def, when they are coloured, then the keywords, the class and the function get their own colours', () => {
    const tokens = highlightForOverlay('class Solution:\n    def twoSum(self, nums: List[int]) -> List[int]:\n', 'python');
    expect(kindOf(tokens, 'class')).toBe('keyword');
    expect(kindOf(tokens, 'def')).toBe('keyword');
    expect(kindOf(tokens, 'Solution')).toBe('type');
    expect(kindOf(tokens, 'twoSum')).toBe('function');
  });

  it('given annotations in a signature, when they are coloured, then the type names are types and the parameter names are plain', () => {
    const tokens = highlightForOverlay('def f(self, nums: List[int], target: int) -> List[int]:', 'python');
    expect(kindOf(tokens, 'List')).toBe('type');
    expect(kindOf(tokens, 'int')).toBe('type');
    expect(plain(tokens, 'nums')).toBe(true);
    expect(plain(tokens, 'self')).toBe(true);
  });

  it('given a comment, a string and a number, when they are coloured, then each is its own kind', () => {
    const tokens = highlightForOverlay('x = "a b" + 42  # note', 'python');
    expect(kindOf(tokens, '"a b"')).toBe('string');
    expect(kindOf(tokens, '42')).toBe('literal');
    expect(kindOf(tokens, '# note')).toBe('comment');
  });

  it('given a call, when it is coloured, then the called name is a function and a variable is plain', () => {
    const tokens = highlightForOverlay('total = add(a, b)', 'python');
    expect(kindOf(tokens, 'add')).toBe('function');
    expect(plain(tokens, 'total')).toBe(true);
  });

  it('given JavaScript, when it is coloured, then its keywords, literals and line comment are found', () => {
    const tokens = highlightForOverlay('const found = null; // none\n', 'javascript');
    expect(kindOf(tokens, 'const')).toBe('keyword');
    expect(kindOf(tokens, 'null')).toBe('literal');
    expect(kindOf(tokens, '// none')).toBe('comment');
    expect(joined(tokens)).toBe('const found = null; // none\n');
  });

  it('given a triple-quoted string over two lines, when it is coloured, then it is one string piece', () => {
    const tokens = highlightForOverlay('"""a\nb"""\nx = 1', 'python');
    expect(tokens[0]).toEqual({ text: '"""a\nb"""', kind: 'string' });
  });

  it('given an unterminated string, when it is coloured, then it runs to the end of its line and nothing is lost', () => {
    const source = "s = 'open\nnext = 1";
    expect(joined(highlightForOverlay(source, 'python'))).toBe(source);
  });
});

describe('the startup overlay line numbers', () => {
  it('given lines that each fit, when they are numbered, then every line has the next number', () => {
    expect(gutterNumbers(['a\n', 'b\n', 'c'])).toBe('1\n2\n3');
  });

  it('given a line that wraps, when it is numbered, then its continuation has no number and the next line follows', () => {
    expect(gutterNumbers(['class S:\n', 'def f(self) ->', 'bool:\n'])).toBe('1\n2\n\n3');
  });

  it('given text that ends with a newline, when it is numbered, then the empty last line is numbered too', () => {
    expect(gutterNumbers(['a\n', 'b\n'])).toBe('1\n2\n3');
  });
});
