import type { CodeSection } from './answer';
export const settings = {
  language: ['Python 3', 'Pseudocode'],
  size: ['10', '11', '12', '13', '14', '16', '18'],
  explanationSize: ['-2', '0', '2', '4', '6'],
  indent: ['2', '4'],
  density: ['Hidden', 'Sparse', 'Medium', 'Dense'],
  length: ['Brief', 'Full'],
  imports: ['Hidden', 'Shown'],
  columns: ['Auto', '1', '2', '3'],
  split: ['Functions', 'Loops', 'Flow'],
  map: ['Right', 'Left', 'Bottom', 'Off'],
  side: ['Right', 'Left'],
  theme: ['Dark', 'OLED', 'Light'],
  guides: ['On', 'Off'],
  scope: ['On', 'Off'],
  brackets: ['On', 'Off'],
  colors: ['On', 'Off'],
  numbers: ['Off', 'On'],
  compact: ['On', 'Off'],
  sticky: ['On', 'Off'],
  smart: ['On', 'Off'],
} as const;
export type Setting = keyof typeof settings;
export type Options = { [K in Setting]: string };
export const defaults: Options = {
  language: 'Python 3',
  size: '12',
  explanationSize: '0',
  indent: '2',
  density: 'Medium',
  length: 'Brief',
  imports: 'Hidden',
  columns: 'Auto',
  split: 'Functions',
  map: 'Bottom',
  side: 'Right',
  theme: 'Dark',
  guides: 'On',
  scope: 'On',
  brackets: 'On',
  colors: 'On',
  numbers: 'Off',
  compact: 'On',
  sticky: 'On',
  smart: 'On',
};
export type Row = {
  text: string;
  step: string;
  line: number;
  comment?: boolean;
  emphasis: boolean;
  fold?: 'imports' | 'context';
  first: boolean;
};
export function readingRow(rows: readonly Row[], anchor: { step: string; line: number }) {
  const same = rows.filter((row) => row.step === anchor.step);
  const available = same.length ? same : rows;
  return available.find((row) => row.line >= anchor.line) ?? available.at(-1);
}
const isImport = (text: string) => /^(import |from \S+ import )/.test(text);
const isComment = (text: string) => /^(#|\/\/)/.test(text);

/** The line that stands in for folded code, or undefined for a line that is shown. */
function foldOf(text: string, options: Options, hidden: boolean) {
  if (isImport(text)) return options.imports === 'Hidden' ? { fold: 'imports' as const, label: '…  imports' } : undefined;
  return hidden ? { fold: 'context' as const, label: '…  surrounding code' } : undefined;
}

/** Whether a section's note gets a comment line of its own, for want of a comment to join. */
function notesOwnLine(options: Options, commentedCode: boolean) {
  return options.density === 'Dense' || (!commentedCode && options.density !== 'Hidden');
}

export function rowsFor(code: readonly CodeSection[], options: Options, focus?: readonly string[]) {
  const rows: Row[] = [];
  let line = 0;
  // Measure the first block across sections so streaming and later folds keep the same depth.
  const unit = code.flatMap(s => options.language === 'Pseudocode' && s.pseudo ? s.pseudo : s.lines)
    .find(source => /^\s+\S/.test(source))?.match(/^\s+/)?.[0].length ?? 2;
  for (const section of code) line = addSection(rows, section, options, line, !!focus && !focus.includes(section.step), unit);
  return rows;
}

function addSection(rows: Row[], section: CodeSection, options: Options, from: number, hidden: boolean, unit: number) {
  const { note } = section;
  const pseudo = options.language === 'Pseudocode' && section.pseudo;
  const lines = pseudo || section.lines;
  const marks = pseudo ? (section.pseudoHighlights ?? []) : section.highlighted;
  const brief = options.length === 'Brief';
  const ownLine = notesOwnLine(options, !pseudo && lines.some((l) => l.trimStart().startsWith('#')));
  let line = from;
  let first = true;
  let commented = false;
  let added = false;
  function add(text: string, i: number, fold?: Row['fold']) {
    const comment = isComment(text.trimStart());
    rows.push({ step: section.step, line, text, first, comment, emphasis: marks.includes(i), fold });
    first = false;
  }
  function addComment(text: string, prefix: string, i: number) {
    if (options.density === 'Hidden' || (commented && options.density === 'Sparse')) return;
    commented = true;
    const joined = note && !brief && options.density !== 'Dense' && !added ? ' ' + note : '';
    add(prefix + (brief ? text.split(/(?<=[.!?]) | — /)[0] : text) + joined, i);
    if (options.density !== 'Dense') added = true;
  }
  function addNote(prefix: string, i: number) {
    const marked = marks.includes(i) || (i === 0 && !marks.length);
    if (!note || added || !ownLine || !marked) return;
    add(prefix + (pseudo ? '// ' : '# ') + (brief ? note.split('. ')[0] : note), i);
    added = true;
  }
  lines.forEach((source, i) => {
    line++;
    const text = source.trimStart();
    const prefix = ' '.repeat(Math.round((source.length - text.length) / unit) * Number(options.indent));
    const folded = foldOf(text, options, hidden);
    if (folded) {
      if (rows.at(-1)?.fold !== folded.fold) add(folded.label, -1, folded.fold);
      return;
    }
    if (!text && options.compact === 'On') return;
    if (isComment(text)) return addComment(text, prefix, i);
    addNote(prefix, i);
    add(prefix + text, i);
  });
  return line;
}
export function wrap(rows: Row[], width: number, smart: boolean) {
  const result: Row[] = [];
  for (const row of rows) {
    let rest = row.text;
    const indent = ' '.repeat(Math.min(Math.floor(width / 3), rest.length - rest.trimStart().length + 2));
    let first = row.first;
    while (rest.length > width && width > 6) {
      const part = rest.slice(0, width);
      const mark = smart ? Math.max(...[' ', ',', '(', '+', '['].map((c) => part.lastIndexOf(c) + 1)) : 0;
      const cut = mark > width / 2 ? mark : width;
      result.push({ ...row, first, text: part.slice(0, cut) });
      first = false;
      rest = indent + rest.slice(cut);
    }
    result.push({ ...row, first, text: rest });
  }
  return result;
}
export function paginate(rows: Row[], height: number, split: string) {
  const pages: Row[][] = [];
  let from = 0;
  while (from < rows.length) {
    let end = Math.min(rows.length, from + height);
    if (end < rows.length && split !== 'Flow') {
      const min = from + Math.floor(height * 0.43);
      for (let i = end; i > min; i--) {
        if (
          rows[i].first ||
          (split === 'Loops' && /^(for |while |WHILE |FOR )/.test(rows[i].text.trimStart()))
        ) {
          end = i;
          break;
        }
      }
      if (end > from + 1 && /[:(]$/.test(rows[end - 1].text.trimEnd())) end--;
    }
    pages.push(rows.slice(from, end));
    from = end;
  }
  return pages;
}
export function layout(
  rows: Row[],
  options: Options,
  width: number,
  height: number,
  font: number,
  left: number
) {
  const lineHeight = Math.ceil(font * 1.3);
  const capacity = Math.max(3, Math.floor((height - 12) / lineHeight));
  function choice(n: number) {
    const inset = n === 3 ? Math.ceil(left / 3) : left;
    const chars = Math.max(
      9,
      Math.floor((width / n - inset - 16) / (font * 0.61)) - (options.numbers === 'On' ? 5 : 0)
    );
    const wrapped = wrap(rows, chars, options.smart === 'On');
    const pages = paginate(wrapped, capacity, options.split);
    if (n === 2 && pages.length === 1 && wrapped.length > capacity * 0.78) {
      // A near-full page can become a spread without splitting a function.
      const middle = wrapped.length / 2;
      const boundaries = wrapped
        .map((row, i) => (row.first ? i : 0))
        .filter((i) => Math.abs(i - middle) <= middle * 0.4);
      const at = boundaries.sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle))[0];
      if (at) pages.push(pages[0].splice(at));
    }
    const last = pages.at(-1);
    const clearRows = Math.max(2, Math.floor((height - 82) / lineHeight));
    if (n > 1 && pages.length > n && last && last.length > clearRows) {
      // Only the final column cannot be swiped out from under the floating controls.
      const boundary = last.findIndex((r, i) => i >= last.length / 2 && i <= clearRows && r.first);
      let cut = boundary > 0 ? boundary : Math.ceil(last.length / 2);
      while (cut > 1 && last[cut]?.line === last[cut - 1].line) cut--;
      pages.push(last.splice(cut > 1 ? cut : Math.ceil(last.length / 2)));
    }
    const visible = pages.slice(0, n).flat().length;
    const score =
      (visible === wrapped.length ? 10000 : visible) -
      (wrapped.length - rows.length) * 1.8 +
      (n === 2 ? 1 : 0);
    return { n, pages, wrapped, score, chars };
  }
  const available = [choice(1), choice(2), choice(3)].filter(
    (c) => c.n === 1 || (c.chars >= 21 && rows.length > capacity * (c.n - 1) * 0.78 && c.pages.length >= c.n)
  );
  const best =
    available.find((c) => String(c.n) === options.columns) ??
    available.reduce((a, b) => (a.score >= b.score ? a : b));
  return {
    ...best,
    lineHeight,
    capacity,
    available: available.map((c) => String(c.n)),
  };
}

export function mapViewport(
  total: number,
  shown: number,
  stride: number,
  clearance: number,
  position: number
) {
  const limit = Math.max(0, total - shown);
  const range = limit ? stride * limit + clearance : 0;
  const offset = Math.max(0, Math.min(range, position));
  const start = offset / stride;
  const end = Math.min(total, start + shown);
  const at = Math.max(0, Math.min(limit, start));
  const percent = total ? (100 * start) / total : 0;
  const viewport = total ? (100 * (end - start)) / total : 100;
  const scrollTo = (unit: number) => {
    if (unit <= 0 || !limit) return 0;
    return unit >= limit ? range : unit * stride;
  };
  const seek = (fraction: number) => Math.min(range, Math.max(0, (fraction * total - shown / 2) * stride));
  return { range, at, percent, viewport, scrollTo, seek };
}
