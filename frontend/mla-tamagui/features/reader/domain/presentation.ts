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
    rightarrow: '→',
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
  const chars = Array.from(value, c => alphabet['0123456789-+=()aehijklmnoprstuvx'.indexOf(c)]);
  return chars.every(Boolean) ? chars.join('') : mark + '(' + value + ')';
}

function math(value: string) {
  const part = (x: string) => (/^[\w.]+$/.test(x) ? x : '(' + x + ')');
  return value
    .replace(/\\(?:displaystyle|textstyle|scriptstyle|scriptscriptstyle|[bB]ig(?:g)?[lrm]?)(?![a-zA-Z])/g, '')
    .replace(/\\(lfloor|lceil|rfloor|rceil|left|right)(?![a-zA-Z])/g, (_, name) => symbols.get(name) ?? '')
    .replace(
      /\\(?:d?frac|tfrac)(?![a-zA-Z])\s*(?:\{([^{}]+)\}|(\w))\s*(?:\{([^{}]+)\}|(\w))/g,
      (_, a, b, c, d) => part(a ?? b) + '/' + part(c ?? d)
    )
    .replace(/\\sqrt\{([^{}]*)\}/g, '√($1)')
    .replace(
      /\\(?:text|mathit|mathrm|mathbf|mathcal|operatorname)\{([^{}]*)\}/g,
      '$1'
    )
    .replace(/\\([a-zA-Z]+)/g, (_, name) => symbols.get(name) ?? name)
    .replace(/\\([,;!{} ])/g, (_, token) =>
      '{}'.includes(token) ? token : ' '
    )
    .replace(/\b(min|max)_\{\(([^{}]+)\)\}/g, '$1 over ($2)')
    .replace(/\b(min|max)_\{([^{}]+)\}/g, '$1 over $2')
    .replace(/([_^])(?:\{([^{}]+)\}|(-?\d+|[A-Za-z]))/g, (_, op, a, b) => indexText(op, a ?? b))
    .replace(/\s*([+=≤≥≠])\s*/g, ' $1 ')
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
