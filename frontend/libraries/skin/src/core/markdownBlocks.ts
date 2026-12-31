export type MarkdownBlock =
  | { kind: 'heading'; level: number; text: string }
  | { kind: 'code'; language: string; code: string }
  | { kind: 'quote'; text: string }
  | { kind: 'list'; ordered: boolean; items: string[] }
  | { kind: 'rule' }
  | { kind: 'paragraph'; text: string };

/** The block that starts at a line (null for a blank one) and how many lines it takes. */
type Taken = { block: MarkdownBlock | null; lines: number };
type Reader = (lines: readonly string[]) => Taken | null;

const QUOTE = /^>\s?/;
const LIST_ITEM = /^\s*([-*+]|\d+[.)])\s+/;
const OTHER_BLOCK = /^(```|#{1,6}\s|>\s?|\s*([-*+]|\d+[.)])\s+)/;

function leading(lines: readonly string[], belongs: (line: string) => boolean): string[] {
  const end = lines.findIndex((line) => !belongs(line));
  return lines.slice(0, end < 0 ? lines.length : end);
}

const code: Reader = (lines) => {
  const fence = /^```\s*(\S*)\s*$/.exec(lines[0] ?? '');
  if (!fence) return null;
  const body = leading(lines.slice(1), (line) => !/^```\s*$/.test(line));
  return { block: { kind: 'code', language: fence[1] ?? '', code: body.join('\n') }, lines: body.length + 2 };
};

const heading: Reader = (lines) => {
  const found = /^(#{1,6})\s+(.*)$/.exec(lines[0] ?? '');
  return found && { block: { kind: 'heading', level: found[1]!.length, text: found[2] ?? '' }, lines: 1 };
};

const rule: Reader = (lines) => (/^\s*([-*_])\s*(\1\s*){2,}$/.test(lines[0] ?? '') ? { block: { kind: 'rule' }, lines: 1 } : null);

const quote: Reader = (lines) => {
  const quoted = leading(lines, (line) => QUOTE.test(line));
  return quoted.length > 0 ? { block: { kind: 'quote', text: quoted.map((line) => line.replace(QUOTE, '')).join(' ') }, lines: quoted.length } : null;
};

const list: Reader = (lines) => {
  const items = leading(lines, (line) => LIST_ITEM.test(line));
  const ordered = /\d/.test(LIST_ITEM.exec(lines[0] ?? '')?.[1] ?? '');
  return items.length > 0 ? { block: { kind: 'list', ordered, items: items.map((line) => line.replace(LIST_ITEM, '')) }, lines: items.length } : null;
};

const blank: Reader = (lines) => (lines[0]?.trim() === '' ? { block: null, lines: 1 } : null);

// The first line is always taken: one that only looks like the start of another block (a fence with two words) would end no block at all.
function paragraph([first = '', ...rest]: readonly string[]): Taken {
  const text = [first, ...leading(rest, (line) => line.trim() !== '' && !OTHER_BLOCK.test(line))];
  return { block: { kind: 'paragraph', text: text.join(' ') }, lines: text.length };
}

const READERS: readonly Reader[] = [code, heading, rule, quote, list, blank];

/** The blocks of a Markdown text, for a skin to draw each its own way. */
export function parseMarkdownBlocks(source: string): MarkdownBlock[] {
  const blocks: MarkdownBlock[] = [];
  let lines = source.replace(/\r\n/g, '\n').split('\n');
  while (lines.length > 0) {
    let taken: Taken | null = null;
    for (const read of READERS) taken ??= read(lines);
    taken ??= paragraph(lines);
    if (taken.block) blocks.push(taken.block);
    lines = lines.slice(taken.lines);
  }
  return blocks;
}
