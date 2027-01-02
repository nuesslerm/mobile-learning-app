const symbols = new Map(
  Object.entries({
    lfloor: '⌊',
    rfloor: '⌋',
    lceil: '⌈',
    rceil: '⌉',
    le: '≤',
    leq: '≤',
    ge: '≥',
    geq: '≥',
    ne: '≠',
    neq: '≠',
    approx: '≈',
    times: '×',
    cdot: '·',
    div: '÷',
    pm: '±',
    infty: '∞',
    to: '→',
    mapsto: '↦',
    longmapsto: '↦',
    rightarrow: '→',
    longrightarrow: '→',
    longleftarrow: '←',
    Longrightarrow: '⇒',
    leftarrow: '←',
    Rightarrow: '⇒',
    sum: '∑',
    prod: '∏',
    dots: '…',
    ldots: '…',
    cdots: '⋯',
    in: '∈',
    notin: '∉',
    subseteq: '⊆',
    emptyset: '∅',
    bigvee: '⋁',
    bigwedge: '⋀',
    wedge: '∧',
    vee: '∨',
    land: '∧',
    lor: '∨',
    varnothing: '∅',
    forall: '∀',
    exists: '∃',
    cup: '∪',
    cap: '∩',
    pi: 'π',
    theta: 'θ',
    Theta: 'Θ',
    alpha: 'α',
    beta: 'β',
    Delta: 'Δ',
    Omega: 'Ω',
    log: 'log',
    min: 'min',
    max: 'max',
    left: '',
    right: '',
    quad: ' ',
    qquad: ' ',
    bmod: 'mod',
  })
);

const subscript = '₀₁₂₃₄₅₆₇₈₉₋₊₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ';
const superscript = '⁰¹²³⁴⁵⁶⁷⁸⁹⁻⁺⁼⁽⁾ᵃᵉʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛˣ';

function indexText(mark: string, value: string) {
  const alphabet = mark === '_' ? subscript : superscript;
  const chars = Array.from(value, (c) => alphabet['0123456789-+=()aehijklmnoprstuvx'.indexOf(c)]);
  return chars.every(Boolean) ? chars.join('') : mark + '(' + value + ')';
}

function math(value: string) {
  const part = (x: string) => (/^[\w.]+$/.test(x) ? x : '(' + x + ')');
  return value
    .replace(/\\begin\{cases\}([\s\S]*?)\\end\{cases\}/g, (_, rows: string) =>
      '\n' + rows.split('\\\\').map((row) => row.replace(/&/g, ' ')).join('\n')
    )
    .replace(/\\\$(?=\d)/g, '$')
    .replace(/\\(?:displaystyle|textstyle|scriptstyle|scriptscriptstyle|[bB]ig(?:g)?[lrm]?)(?![a-zA-Z])/g, '')
    .replace(/\\(lfloor|lceil|rfloor|rceil|left|right)(?![a-zA-Z])/g, (_, name) => symbols.get(name) ?? '')
    .replace(
      /\\(?:d?frac|tfrac)(?![a-zA-Z])\s*(?:\{([^{}]+)\}|(\w))\s*(?:\{([^{}]+)\}|(\w))/g,
      (_, a, b, c, d) => part(a ?? b) + '/' + part(c ?? d)
    )
    .replace(/\\xrightarrow\{((?:[^{}]|\{[^{}]*\})*)\}/g, ' → ($1) ')
    .replace(/\\(land|lor|wedge|vee)(?=\\)/g, (_, name) => ' ' + symbols.get(name) + ' ')
    .replace(/\\sqrt\{([^{}]*)\}/g, '√($1)')
    .replace(/\\(?:texttt|text|mathit|mathrm|mathbf|mathcal|operatorname)\{([^{}]*)\}/g, '$1')
    .replace(/\\([a-zA-Z]+)/g, (_, name) => symbols.get(name) ?? name)
    .replace(/\\([,;!{} ])/g, (_, token) => ('{}'.includes(token) ? token : ' '))
    .replace(/\b(min|max)_\{\(([^{}]+)\)\}/g, '$1 over ($2)')
    .replace(/\b(min|max)_\{([^{}]+)\}/g, '$1 over $2')
    .replace(/([_^])(?:\{([^{}]+)\}|(-?\d+|[A-Za-z]))/g, (_, op, a, b) => indexText(op, a ?? b))
    .replace(/\s*([+=≤≥≠∧∨∈∉])\s*/g, ' $1 ')
    .replace(/,(?![\s\d])/g, ', ')
    .replace(/([⌊⌈])\s+/g, '$1')
    .replace(/\s+([⌋⌉])/g, '$1')
    .trim();
}

export function notation(text: string) {
  return text.replace(
    /\\\(([\s\S]*?)\\\)|\\\[([\s\S]*?)\\\]|\$\$([\s\S]*?)\$\$|\$([^\s$\n](?:[^$\n]*?[^\s$\n])?)\$(?!\d)/g,
    (_, ...matches) => math(matches.slice(0, 4).find((x) => x !== undefined))
  );
}

const bullet = /^[-*•]\s+/;
export function cues(question: string) {
  const lines = question.trim().split('\n');
  if (!bullet.test(lines[0])) return [];
  const end = lines.findIndex((line) => !bullet.test(line));
  return lines
    .slice(0, end < 0 ? 3 : Math.min(end, 3))
    .map((line) => notation(line.replace(bullet, '').trim()));
}

export function statement(question: string) {
  if (!cues(question).length) return question;
  const body = question.replace(/^(?:[-*•][ \t]+[^\n]*\n){1,3}\s*/, '');
  return body.trim() || question;
}

export function sourcePreview(blocks: readonly { role: string; text: string }[]) {
  let heading = '';
  for (const { role, text } of blocks) {
    if (role !== 'AXHeading' && role !== 'AXStaticText') continue;
    const line = text.replace(/[\uE000-\uF8FF\uFFFD]/gu, '').replace(/\s+/gu, ' ').trim();
    if (!/\p{L}/u.test(line) || line === heading) continue;
    if (/^(?:log ?in|sign ?in|sign up|register|anmelden|registrieren)\b|^https?:\/\//i.test(line)) continue;
    if (role === 'AXHeading') heading = line;
    else if (heading) break;
    else if (line.length >= 5 && !/^[A-Z ]+$/.test(line)) return notation(line);
  }
  return notation(heading);
}

function paths(source: string) {
  const [header, ...lines] = source
    .split(/[\n;]/)
    .map((s) => s.trim())
    .filter(Boolean);
  if (!/^(?:graph|flowchart)\s+(?:LR|RL|TB|TD|BT)$/.test(header)) return [];
  const labels = new Map<string, string>();
  const rows: string[][] = [];
  for (const line of lines) {
    const row: string[] = [];
    for (const node of line.split('-->')) {
      const match = /^(\w+)(?:\[([^[\]<>]+)\])?$/.exec(node.trim());
      if (!match) return [];
      if (match[2]) labels.set(match[1], match[2].replace(/^"(.*)"$/, '$1'));
      row.push(match[1]);
    }
    rows.push(row);
  }
  return rows.map((row) => row.map((id) => labels.get(id) ?? id));
}

/** A row of index:value pairs describes input, so its final cell need not be the result. */
export function exampleRow(nodes: readonly string[], walkthrough: readonly string[] = []) {
  const indices = nodes.map((node) => /^(\d+)\s*:\s*\S/.exec(node)?.[1]);
  if (!indices.every(Boolean)) return { indexed: false, result: nodes.length - 1 };
  const returned = new Set<string>();
  for (const step of walkthrough) {
    const match = /^(?:[•-]|\d+[.)])?\s*returns?\s+(?:the\s+)?index\s+(\d+)(?:[.!]?$|\s+(?:because|since)\b)/i.exec(step);
    if (match) returned.add(match[1]);
  }
  const [index] = returned;
  const result = returned.size === 1 ? indices.indexOf(index) : -1;
  return { indexed: true, result: result === indices.lastIndexOf(index) ? result : -1 };
}

export function illustration(text: string) {
  const parts: (string | string[][])[] = [];
  const chunks = text.split(/^(?:~~~|\x60{3})mermaid[ \t]*\r?\n?/im);
  for (const [index, chunk] of chunks.entries()) {
    let prose = chunk;
    if (index) {
      const end = /^(?:~~~|\x60{3})[ \t]*$/m.exec(chunk);
      if (!end) break;
      const rows = paths(chunk.slice(0, end.index));
      if (rows.length) parts.push(rows);
      prose = chunk.slice(end.index + end[0].length);
    }
    const readable = prose.replace(/^(?:~~~|\x60{3})[\w-]*[ \t]*$/gm, '').trim();
    if (readable) parts.push(readable);
  }
  return parts;
}

function arrivalTimes(rows: string[][]) {
  const queue: [number, number][] = [];
  rows.forEach((row, y) =>
    row.forEach((v, x) => {
      if (v === '0') queue.push([x, y]);
    })
  );
  if (!queue.length) return false;
  for (const [x, y] of queue) {
    for (const [i, j] of [
      [x - 1, y],
      [x + 1, y],
      [x, y - 1],
      [x, y + 1],
    ]) {
      if (rows[j]?.[i] !== '+') continue;
      rows[j][i] = String(Number(rows[y][x]) + 1);
      queue.push([i, j]);
    }
  }
  for (const row of rows) {
    for (const [i, cell] of row.entries()) if (cell === '+') row[i] = '∞';
  }
  return true;
}

// A numeric wave can describe either the initial cells or their arrival times.
function waveLine(example: string) {
  const match = /^(?:(Illustration[^\n]*?)\s+)?(Wave:[^\n]+?)(?:\s*\(Illustration\))?(?:\n[\s\S]*)?$/i.exec(example);
  if (!match) return example;
  const line = match[2].trim();
  return (match[1] || /\(Illustration\)/i.test(example)) && gridExample(line)
    ? 'Illustration ' + line
    : line;
}

export function sourceWave(example: string, source: string) {
  const line = waveLine(example);
  if (gridExample(line)?.wave) return line;
  const result = numericWave(line, source);
  return result !== line ? result : example;
}

function numericWave(example: string, source: string) {
  const match = /^Wave:\s*([12. /]+?)\s*(?:→|->)\s*(.{1,24})$/i.exec(example);
  if (!match || !match[1].includes('2') || !match[1].includes('1')) return example;
  const cells = match[1].split('/').map((line) => line.trim().split(/\s+/));
  if (cells.some((row) => row.some((cell) => cell.length !== 1))) return example;
  const input = cells.map((row) => row.map((cell) => (cell === '.' ? 0 : Number(cell))));
  if (
    !/\b0 (?:representing|means|is) (?:an? )?(?:empty|blocked)\b/i.test(source) ||
    !/\b1 (?:representing|means|is) (?:an? )?(?:fresh|target|uninfected)\b/i.test(source) ||
    !/\b2 (?:representing|means|is) (?:an? )?(?:rotten|source|infected)\b/i.test(source) ||
    !source.replace(/\s/g, '').includes(JSON.stringify(input))
  ) return example;
  const wave = example.replace(match[1], match[1].replace(/2/g, '0').replace(/1/g, '+'));
  return gridExample(wave) ? wave : example;
}

export function gridExample(text: string) {
  const match = /^(Illustration[.:]?\s*)?(Grid|Wave):\s*([^→\n]+?)\s*(?:→|->)\s*(.{1,24})$/i.exec(
    text.trim()
  );
  if (!match) return;
  const rows = match[3].split('/').map((row) => row.trim().split(/\s+/));
  if (rows.length < 2 || rows.length > 4 || rows[0].length > 6) return;
  const wave = match[2].toLowerCase() === 'wave';
  // Some grids retain 2 for the initial source but use + for every target.
  if (wave && rows.some((row) => row.includes('+')) && !rows.some((row) => row.includes('0'))) {
    for (const row of rows) {
      for (const [i, cell] of row.entries()) if (cell === '2') row[i] = '0';
    }
  }
  const allowed = wave ? /^[.0+]$/ : /^(?:\.|-?\d{1,2})$/;
  if (rows.some((row) => row.length !== rows[0].length || row.some((cell) => !allowed.test(cell)))) return;
  let result = match[4];
  if (wave) {
    if (!arrivalTimes(rows)) return;
    const cells = rows.flat();
    const last = Math.max(...cells.map(Number).filter(Number.isFinite));
    const unit = /\bminutes?\b/i.test(result)
      ? last === 1
        ? ' minute'
        : ' minutes'
      : /\bmins?\b/i.test(result)
        ? ' min'
        : '';
    result = cells.includes('∞') ? '−1' : String(last) + unit;
  }
  return { illustration: !!match[1], rows, result, wave };
}

// Derive the steps and the picture from the same cells, even when the prose counted different starts.
export function waveSteps(example: string) {
  const grid = gridExample(example);
  if (!grid?.wave || !/\bmin(?:utes?)?\b/i.test(example)) return;
  const cells = grid.rows.flat();
  const starts = cells.filter((cell) => cell === '0').length;
  const start = starts === 1 ? 'the square marked 0' : starts === 2 ? 'both zeros together' : 'all zeros together';
  const result = grid.result === '−1'
    ? 'Some squares cannot be reached, so return −1.'
    : grid.result.startsWith('0 ')
      ? 'Nothing needs to spread, so return 0.'
      : `The last square takes ${grid.result} to reach.`;
  return [
    `• Start at ${start}.`,
    '• Move up, down, left or right. Skip blanks.',
    '• Queue new cells at the back. Earlier minutes leave first, so the first visit is fastest.',
    `• ${result}`,
  ];
}

export function labelledPath(expression: string) {
  const parts = expression.split(/\\xrightarrow\{((?:[^{}]|\{[^{}]*\})*)\}/);
  if (parts.length < 3 || parts.length > 7) return;
  const stops = parts.filter((_, i) => i % 2 === 0).map((stop) => stop.trim());
  if (!stops.every((stop) => /^\w{1,4}$/.test(stop))) return;
  const labels = parts.filter((_, i) => i % 2 === 1).map((label) => math(label).trim());
  if (!labels.every((label) => label.length > 0 && label.length <= 24 && !/[{}]/.test(label))) return;
  return { stops, labels };
}

const operations = [
  [/\\min(?![a-zA-Z])/, '\\min', 'Compare all the choices and keep the smallest result.'],
  [/\\max(?![a-zA-Z])/, '\\max', 'Compare all the choices and keep the largest result.'],
  [/\\in(?![a-zA-Z])|∈/, '\\in', 'Use only choices from the set on the right.'],
  [/\\lfloor(?![a-zA-Z])|⌊/, '\\lfloor x \\rfloor', 'Round down to the nearest whole number. For example, 1.5 becomes 1.'],
  [/\\lceil(?![a-zA-Z])|⌈/, '\\lceil x \\rceil', 'Round up to the nearest whole number. For example, 1.5 becomes 2.'],
  [/\\(?:lor|vee)(?![a-zA-Z])|∨/, '\\lor', 'At least one side must be true.'],
  [/\\(?:land|wedge)(?![a-zA-Z])|∧/, '\\land', 'Both sides must be true.'],
] as const;

export function formulaKey(expression: string, terms: readonly { expression: string; meaning: string }[] = []) {
  if (/L_\{\\max\}/.test(expression) && /R_\{\\max\}/.test(expression) && expression.includes('h_i') && !terms.length) {
    return [
      { expression: 'L_{\\max}, R_{\\max}', meaning: 'Tallest bars seen from the left and right.' },
      { expression: 'h_i', meaning: 'Height at position i. Subtract it from the lower wall.' },
    ];
  }
  const missing = operations
    .filter(([op]) => op.test(expression) && !terms.some((term) => op.test(term.expression)))
    .map(([, symbol, meaning]) => ({ expression: symbol, meaning }));
  return [...terms, ...missing];
}

export function basinExample(text: string) {
  const match =
    /^(?:Illustration[.:]?\s*)?Basin:\s*([1-4])\s+([0-3])\s+([1-4])$/i.exec(
      text.trim()
    );
  if (!match) return;
  const heights = match.slice(1).map(Number);
  const [left, floor, right] = heights;
  const level = Math.min(left, right);
  if (floor >= level) return;
  return { heights, level, floor, depth: level - floor };
}

export function basinSteps(text: string) {
  const basin = basinExample(text);
  if (!basin) return;
  const { heights: [left, middle, right], level, depth } = basin;
  const side = left <= right ? 'left' : 'right';
  return [
    `• Tallest so far: left ${left}, right ${right}.`,
    `• Move the ${side} pointer in. Height ${middle} is below ${level}, so both maxima stay put.`,
    `• Above ${level}, water spills over the ${side} wall.`,
    `• Add ${depth} ${depth === 1 ? 'unit' : 'units'}. Neither end holds water.`,
  ];
}

export function decisionRows(steps: readonly string[]) {
  const rows: string[][] = [];
  for (const step of steps.slice(0, 3)) {
    const row = step.replace(/^[•*-]\s*/, '').replace(/\.$/, '').split(/\s+(?:→|->)\s+/);
    if (row.length !== 2 || row.some((cell) => !cell || cell.length > 36)) break;
    rows.push(row);
  }
  return rows.length >= 2 ? rows : undefined;
}

export function constructorGuide(answer: string, rows: string[][], code: readonly string[]) {
  const match = /^(?:• )?(?:const \w+ = )?new (\w+)\((['"][^'"\n]+['"]),\s*\{([^{}\n]+)\}\);?$/.exec(answer.split('\n')[0]);
  if (!match) return;
  const [, owner, script, options] = match;
  const fields = new Map<string, string>();
  for (const entry of options.split(',')) {
    const field = /^\s*(\w+)\s*:\s*(['"])([^'"]+)\2\s*$/.exec(entry);
    if (!field) return;
    fields.set(field[1], field[3]);
  }
  if (!code.some(line => line.trim() === 'class ' + owner + ':')) return;
  const worker = owner === 'SharedWorker';
  const overloaded = worker && code.some(line => /^\s*\w+:\s*(?:str\s*\|\s*WorkerOptions|WorkerOptions\s*\|\s*str)\s*$/.test(line));
  const module = worker && fields.get('type') === 'module' && /\bimports?\b/i.test(answer);
  const credentials = module && code.some(line => /\bcredentials:.*=\s*['"]same-origin['"]/.test(line));
  const labels = rows.map(([choice, effect]) => {
    const key = [...fields].find(([,value]) => value === choice)?.[0];
    const label = key ? key + ': ' + choice : choice;
    if (credentials && /\bcredentials\b/i.test(effect) && /\bimports?\b/i.test(effect)) return [label, 'imports + same-origin cookies by default'];
    return [label, effect];
  });
  return {
    labels,
    heading: overloaded ? 'Second argument: text or options' : module ? 'Import = reuse code from another file' : 'How the call works',
    description: 'JavaScript calls ' + owner + '. Python models its inputs.' +
      (overloaded ? ' The | means “or”.' : module ? ' A sample alone gives no default.' : ''),
    alternative: overloaded && fields.has('name')
      ? 'new ' + owner + '(' + script + ',\n  ' + JSON.stringify(fields.get('name')) + ')'
      : undefined,
    module: module ? 'Modules can import (reuse) other files’ code.' : undefined,
    credentials: credentials
      ? 'Credentials include cookies. “omit” skips them. “include” allows them across origins.'
      : undefined,
  };
}

/** Archived answers may contain a depth trace split across math and prose. Verify each step before drawing. */
export function nestingExample(lines: readonly string[]) {
  const [heading, ...rows] = lines.join('\n').split(/\n+/).map((part) => part.trim()).filter(Boolean);
  const title = /^Illustration,?\s*limit\s*=\s*(\d+):?$/i.exec(heading);
  if (!title || !rows.length || rows.length > 3) return;
  const limit = Number(title[1]);
  const traces = [];
  for (const row of rows) {
    const match = /^([()]{1,10})\s*→\s*d:\s*([\d, ]+?)(?:\s*>\s*(\d+))?\s*→\s*(peak\s+\d+|-1)$/.exec(row);
    if (!match) return;
    const [, brackets, values, exceeded, result] = match;
    const depths = [];
    let depth = 0;
    for (const mark of brackets) {
      depth += mark === '(' ? 1 : -1;
      if (depth < 0) return;
      depths.push(depth);
      if (depth > limit) break;
    }
    const over = depth > limit;
    if (depths.join(',') !== values.replaceAll(' ', '')) return;
    if (over ? result !== '-1' || Number(exceeded) !== limit
      : depth !== 0 || exceeded !== undefined || result.replace(/\s+/g, ' ') !== 'peak ' + Math.max(...depths)) return;
    traces.push({ brackets, depths, over });
  }
  return { limit, traces };
}
