/** The colours of the editor page's contrast syntax palette, so the startup overlay can show code in the same colours before the page is up. */
export const CONTRAST_SYNTAX = {
  text: '#F1F1F4',
  keyword: '#FF3B91',
  type: '#65DCC3',
  function: '#40A990',
  literal: '#AC64FA',
  string: '#9ACC78',
  comment: '#57606D',
  punctuation: '#A0ABB9',
} as const;

export type OverlayTokenKind = keyof typeof CONTRAST_SYNTAX;
export type OverlayToken = { text: string; kind: OverlayTokenKind };
export type OverlayLanguage = 'python' | 'javascript';

const KEYWORDS: Record<OverlayLanguage, ReadonlySet<string>> = {
  python: new Set(['False', 'None', 'True', 'and', 'as', 'assert', 'async', 'await', 'break', 'class', 'continue', 'def', 'del', 'elif', 'else', 'except', 'finally', 'for', 'from', 'global', 'if', 'import', 'in', 'is', 'lambda', 'nonlocal', 'not', 'or', 'pass', 'raise', 'return', 'try', 'while', 'with', 'yield']),
  javascript: new Set(['async', 'await', 'break', 'case', 'catch', 'class', 'const', 'continue', 'default', 'delete', 'do', 'else', 'export', 'extends', 'finally', 'for', 'function', 'if', 'import', 'in', 'instanceof', 'let', 'new', 'of', 'return', 'static', 'super', 'switch', 'this', 'throw', 'try', 'typeof', 'var', 'void', 'while', 'yield']),
};
const LITERALS = new Set(['None', 'True', 'False', 'null', 'undefined', 'true', 'false', 'NaN', 'Infinity']);
const TYPE_NAMES = new Set(['int', 'str', 'float', 'bool', 'bytes', 'list', 'dict', 'set', 'tuple', 'object', 'List', 'Dict', 'Set', 'Tuple', 'Optional', 'Union', 'Any', 'Callable', 'Iterable', 'Sequence', 'number', 'string', 'boolean', 'any', 'unknown', 'never', 'Array', 'Map']);

// One alternative per token class, tried in order at each position; anything else is one plain character.
const TOKEN = /("""[\s\S]*?(?:"""|$)|'''[\s\S]*?(?:'''|$))|(#[^\n]*|\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$))|("(?:\\.|[^"\\\n])*"?|'(?:\\.|[^'\\\n])*'?|`(?:\\.|[^`\\])*`?)|(\b\d[\d_]*(?:\.\d+)?(?:e[+-]?\d+)?\b)|([A-Za-z_$][\w$]*)|([()[\]{}:;,.=+\-*/%<>!&|^~@?])/g;

type Place = { afterDef: boolean; inSignature: boolean; inAnnotation: boolean };
const NOWHERE: Place = { afterDef: false, inSignature: false, inAnnotation: false };

const isCapitalised = (word: string) => word[0] === word[0].toUpperCase() && word[0] !== word[0].toLowerCase();

/** The kind of a name that is neither a literal nor a keyword, from what stands around it. */
function nameKind(word: string, source: string, at: number, place: Place): OverlayTokenKind {
  if (place.afterDef) return isCapitalised(word) && source.slice(0, at).trimEnd().endsWith('class') ? 'type' : 'function';
  if (place.inAnnotation || TYPE_NAMES.has(word)) return 'type';
  return /^\s*\(/.test(source.slice(at + word.length)) ? 'function' : 'text';
}

function afterPunctuation(mark: string, before: string | undefined, place: Place): Place {
  if (mark === '>' && before === '-') return { ...place, inAnnotation: true };
  if (mark === ':') return { ...place, inAnnotation: place.inSignature };
  if (mark === ',' || mark === ')' || mark === '=') return { ...place, inAnnotation: false };
  return place;
}

/** Cuts `source` into coloured pieces by simple lexical rules; it is a stand-in for the page's parser, not a copy of it. Joined, the pieces are `source`. */
export function highlightForOverlay(source: string, language: OverlayLanguage): OverlayToken[] {
  const tokens: OverlayToken[] = [];
  const keywords = KEYWORDS[language];
  const comments = language === 'python' ? /^#/ : /^\/[/*]/;
  let last = 0;
  let place = NOWHERE;
  const push = (text: string, kind: OverlayTokenKind) => {
    if (!text) return;
    const previous = tokens[tokens.length - 1];
    if (previous && previous.kind === kind && kind === 'text') previous.text += text;
    else tokens.push({ text, kind });
  };
  const pushWord = (word: string, at: number) => {
    if (LITERALS.has(word)) push(word, 'literal');
    else if (keywords.has(word)) {
      const afterDef = word === 'def' || word === 'class' || word === 'function';
      place = { ...place, afterDef, inSignature: word === 'def' };
      push(word, 'keyword');
      return;
    } else push(word, nameKind(word, source, at, place));
    place = { ...place, afterDef: false };
  };
  for (const match of source.matchAll(TOKEN)) {
    const [text, triple, comment, string, number, word, punctuation] = match;
    const at = match.index ?? 0;
    push(source.slice(last, at), 'text');
    last = at + text.length;
    if (triple || string) push(text, 'string');
    else if (comment) push(text, comments.test(text) ? 'comment' : 'punctuation');
    else if (number) push(text, 'literal');
    else if (punctuation) {
      place = afterPunctuation(punctuation, source[at - 1], place);
      push(text, 'punctuation');
    } else if (word) pushWord(word, at);
    if (text.includes('\n')) place = NOWHERE;
  }
  push(source.slice(last), 'text');
  return tokens;
}

/** The line-number column for text laid out as `visualLines` (each with its newline, as the platform reports them): a wrapped continuation gets no number. */
export function gutterNumbers(visualLines: readonly string[]): string {
  const rows: string[] = [];
  let number = 0;
  visualLines.forEach((line, index) => {
    const startsLine = index === 0 || visualLines[index - 1].endsWith('\n');
    rows.push(startsLine ? String(++number) : '');
  });
  if (visualLines.length > 0 && visualLines[visualLines.length - 1].endsWith('\n')) rows.push(String(++number));
  return rows.join('\n');
}
