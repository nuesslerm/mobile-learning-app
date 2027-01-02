import { z } from 'zod';
import { basinSteps, constructorGuide, decisionRows, gridExample, labelledPath, notation, sourceWave, waveSteps } from './presentation';
import type { CodeSection } from './answer';
import {
  append,
  empty,
  start,
  update,
  sequence,
  solution,
  type Position,
  type Evidence,
  type Journal,
  type Path,
  type Turn,
} from './journal';

const source = z.object({
  id: z.string(),
  kind: z.enum(['image', 'ax', 'chat', 'speech']),
  desktop: z
    .object({
      requested: z.enum(['ax', 'screenshot', 'hybrid']),
      sequence: z.number(),
      ax: z
        .object({
          scope: z.enum(['document', 'visible']),
          blocks: z.array(z.object({ role: z.string(), text: z.string() })),
        })
        .optional(),
    })
    .optional(),
  text: z.string(),
  at: z.number(),
  uri: z.string().optional(),
});
const answer = z.object({
  id: z.string(),
  thread: z.string(),
  base: z.string().nullable().optional(),
  steps: z
    .array(
      z.object({
        id: z.string(),
        start: z.number(),
        end: z.number(),
        emphasis: z.array(z.number()),
      })
    )
    .optional(),
  question: z.string(),
  problem: z.string(),
  parent: z.string().nullable(),
  previous: z.string().nullable(),
  level: z.number(),
  status: z.enum(['working', 'failed', 'complete', 'interrupted', 'unavailable']),
  generation: z.number(),
  base_complete: z.boolean().optional(),
  missing: z.array(z.string()).optional(),
  text: z.string(),
  sources: z.array(source),
  read: z.boolean(),
  archived: z.boolean(),
});
export const snapshot = z.object({
  seq: z.number(),
  selected: z.string().nullable(),
  answers: z.array(answer),
});
export type Snapshot = z.infer<typeof snapshot>;
export type RemoteAnswer = z.infer<typeof answer>;
export type Submission = {
  id: string;
  parent?: string;
  mode: 'new' | 'fork' | 'revise' | 'continue';
  sources: Evidence[];
  pseudo?: boolean;
};
export type ProblemFeed = {
  close: () => void;
  submit: (input: Submission) => Promise<void>;
  select: (id: string) => void;
  retry: (id: string) => void;
  retryDelivery?: () => void;
};
const event = z.discriminatedUnion('type', [
  z.object({ type: z.literal('problem.answer'), seq: z.number(), answer }),
  z.object({
    type: z.literal('problem.delta'),
    seq: z.number(),
    id: z.string(),
    generation: z.number(),
    offset: z.number(),
    text: z.string(),
  }),
  z.object({
    type: z.literal('problem.selected'),
    seq: z.number(),
    id: z.string(),
    question: z.string(),
  }),
  z.object({
    type: z.literal('problem.lifecycle'),
    seq: z.number(),
    problem: z.string(),
    deleted: z.boolean(),
    archived: z.boolean(),
  }),
  snapshot.extend({ type: z.literal('problem.snapshot') }),
]);

export function applyEvent(state: Snapshot, raw: unknown): Snapshot {
  const change = event.parse(raw);
  if (change.seq <= state.seq) return state;
  if (change.type === 'problem.snapshot') return change;
  if (change.seq !== state.seq + 1) throw new Error('Missing reader event');
  const next = { ...state, seq: change.seq, answers: [...state.answers] };
  switch (change.type) {
    case 'problem.answer': {
      const entry = change.answer;
      const i = next.answers.findIndex((a) => a.id === entry.id);
      if (i === -1) next.answers.push(entry);
      else if (next.answers[i].generation <= entry.generation) next.answers[i] = entry;
      if (i === -1 && !entry.base && (!entry.parent || (entry.previous && entry.previous === next.selected)))
        next.selected = entry.id;
      break;
    }
    case 'problem.delta': {
      const i = next.answers.findIndex((a) => a.id === change.id);
      const current = next.answers[i];
      if (!current) throw new Error('Missing reader answer');
      if (current.generation !== change.generation) break;
      if (change.offset !== 0 && new TextEncoder().encode(current.text).length !== change.offset)
        throw new Error('Missing answer text');
      next.answers[i] = {
        ...current,
        text: (change.offset === 0 ? '' : current.text) + change.text,
      };
      break;
    }
    case 'problem.selected':
      next.selected = change.id;
      next.answers = next.answers.map((a) => (a.question === change.question ? { ...a, read: true } : a));
      break;
    case 'problem.lifecycle':
      next.answers = change.deleted
        ? next.answers.filter((a) => a.problem !== change.problem)
        : next.answers.map((a) => (a.problem === change.problem ? { ...a, archived: change.archived } : a));
      if (!next.answers.some((a) => a.id === next.selected && !a.archived)) next.selected = null;
  }
  return next;
}

/** A heading while it still streams in, or one this format does not know. */
const partialHeading = /^#{1,2}(?: [A-Za-z]*)?$/;

function codeLanguage(label: string, known: ReadonlyMap<string, unknown>) {
  const language = label
    .toLowerCase()
    .replace('python3', 'python')
    .replace(/^(text|pseudo|plaintext)$/, 'pseudocode');
  return language || (known.has('python') ? 'pseudocode' : 'python');
}

function isCodeBlock(section: string, language: string, blocks: ReadonlyMap<string, string[]>) {
  if (section === 'code') return true;
  return section === 'example' && language === 'pseudocode' && blocks.has('python') && !blocks.has('pseudocode');
}

function readStream(text: string) {
  const fields = new Map<string, string>();
  const blocks = new Map<string, string[]>();
  let fenceInProse: string | undefined;
  let section = '',
    block = '';
  const appendLine = (line: string) => fields.set(section, (fields.get(section) ?? '') + line + '\n');
  const inputOutput = /^(## Example[ \t]*\n\s*)(~~~|\x60{3})(?:text|plaintext)?\n([^\x60~]+?)\n\2\s*\n\2(?:text|plaintext)?\n([^\x60~]+?)\n\2[ \t]*$/gm;
  const labeled = text.replace(inputOutput, '$1Input: $3\n\nOutput: $4');
  for (const line of labeled.split('\n')) {
    const fence = /^\s*(?:```|~~~)([\w-]*)\s*$/.exec(line);
    if (block) {
      if (fence) block = '';
      else if (!/^`{1,2}$/.test(line)) blocks.get(block)?.push(line);
      continue;
    }
    if (fenceInProse !== undefined) {
      if (fenceInProse === 'mermaid' || !fence) appendLine(line);
      if (fence) fenceInProse = undefined;
      continue;
    }
    if (fence && section) {
      if (isCodeBlock(section, fence[1], blocks)) {
        block = codeLanguage(fence[1], blocks);
        blocks.set(block, []);
      } else {
        fenceInProse = fence[1].toLowerCase();
        if (fenceInProse === 'mermaid') appendLine(line);
      }
      continue;
    }
    const name = /^##\s+(Question|Sources|Answer|Code|Example|Takeaway|Walkthrough|Cost)\s*$/i.exec(line);
    if (name) section = name[1].toLowerCase();
    else if (section && !partialHeading.test(line)) appendLine(line);
  }
  return { fields, blocks };
}

function plainText(markdown = '') {
  return notation(markdown)
    .trim()
    .replace(/^#{1,6}[ \t]+/gm, '')
    .replace(/^>[ \t]+/gm, '')
    .replace(/\[([^\]\n]+)\]\(https?:\/\/[^)]+\)/g, '$1')
    .replace(/^([ \t]*)[*-][ \t]+/gm, '$1• ')
    .replace(/(?<![\w\x60])__([^_\n]+)__(?![\w\x60])/g, '$1')
    .replace(/(?<![\w*\x60])\*([^*\s][^*\n]*?)\*(?![\w*\x60])/g, '$1')
    .replace(/`([^`\n]+)`/g, '$1')
    .replace(/\*\*([^*\n]+)\*\*/g, '$1')
    .replace(/^[ \t]*\|(?:[ \t]*:?-{2,}:?[ \t]*\|)+[ \t]*(?:\n|$)/gm, '')
    .replace(/^\|(.+)\|[ \t]*$/gm, (_, row: string) => row.split('|').map((cell) => cell.trim()).join('  ·  '))
    .replace(/\n{3,}/g, '\n\n');
}

function streamedCode(blocks: ReadonlyMap<string, string[]>) {
  const lines = blocks.get('python') ?? [];
  const pseudo = blocks.get('pseudocode');
  while (lines.length && !lines.at(-1)?.trim()) lines.pop();
  if (!lines.length && !pseudo?.length) return undefined;
  const highlighted = lines.flatMap((line, index) => (line.trimStart().startsWith('#') ? [index] : []));
  return [{ step: 'solution', lines, pseudo, highlighted }];
}

function hasHalfPriceRule(sources: string) {
  return /\bcoupon\b/i.test(sources) && /\bhalve\b/i.test(sources) && /\brounded down\b/i.test(sources);
}

function directFare(example: string, sources: string) {
  if (!hasHalfPriceRule(sources)) return;
  const lines = example.split('\n').map((line) => line.trim()).filter(Boolean);
  if (lines.length !== 7) return;
  const [label, input, size, leg, calculation, output, total] = lines;
  if (!/^Illustration[.:]?$/i.test(label) || !/^Input:$/i.test(input) || !/^2\s+1$/.test(size)) return;
  const edge = /^1\s+2\s+([1-9]\d{0,6})$/.exec(leg);
  const change = /^Calculation:\s*\$?(\d+) discounted to \$?(\d+)\.?$/i.exec(calculation);
  if (!edge || !change || !/^Output:$/i.test(output) || total !== change[2]) return;
  const [, full, paid] = change;
  if (edge[1] !== full || Math.floor(Number(full) / 2) !== Number(paid)) return;
  return {
    cue: 'Illustration',
    expression: String.raw`1 \xrightarrow{${full}\to${paid}} 2`,
    after: Number(full) % 2 ? `Half of ${full} rounds down to ${paid}.` : `Half of ${full} is ${paid}.`,
  };
}

function displayFormula(answer = '') {
  const block = /(?:^|\n)[ \t]*(?:\$\$([^$]+)\$\$|\$([^$\n]+)\$|\\\[([\s\S]+?)\\\]|\\\((.+?)\\\))[ \t]*(?=\n|$)/;
  const match = block.exec(answer.trimEnd());
  if (!match || match[4]?.includes('\\)')) return;
  const expression = (match[1] ?? match[2] ?? match[3] ?? match[4]).trim();
  if (!expression || expression.length > 300) return;
  return {
    expression,
    cue: plainText(answer.slice(0, match.index)),
    after: plainText(answer.slice(match.index + match[0].length)) || undefined,
  };
}

function fareDiagram(example: ReturnType<typeof displayFormula>, sources: string) {
  if (!example?.after || !hasHalfPriceRule(sources)) return example;
  const path = labelledPath(example.expression);
  if (!path || !path.stops.every((stop) => /^\d+$/.test(stop))) return example;
  const prices = path.labels.map((label) => label.split(/\s*→\s*/));
  if (prices.some((pair) => pair.length > 2 || !pair.every((p) => /^\d{1,9}$/.test(p)))) return example;
  const cuts = prices.filter((pair) => pair.length === 2);
  if (cuts.length !== 1) return example;
  const [full, half] = cuts[0];
  if (Math.floor(Number(full) / 2) !== Number(half)) return example;
  const paid = prices.map((pair) => pair[1] ?? pair[0]);
  const sum = paid.reduce((total, price) => total + Number(price), 0);
  const equation = paid.join(' + ') + ' = ' + sum;
  const [caption, total, extra] = example.after.split(/\n+/);
  if (extra || total !== equation) return example;

  // Omit an input list only if the diagram accounts for every edge in order.
  const edges = prices.map(([price], i) => `${path.stops[i]} ${path.stops[i + 1]} ${price}`);
  const input = [`${path.stops.length} ${edges.length}`, ...edges].join('; ');
  const illustrated = example.cue === `Illustration input: ${input}. Output: ${sum}.`;
  if (example.cue && !illustrated) return example;
  const discount = `⌊${full}/2⌋`;
  const change = caption.match(/\d+|⌊|⌋/g)?.join(' ');
  const rest = prices.filter((pair) => pair.length === 1).map(([price]) => price);
  const expanded = [full, '⌊', full, '2', '⌋', half, ...rest].join(' ');
  if (!/^[^.!?]+[.]?$/.test(caption) || !/\b(becomes|halve[ds]?|discount|coupon)\b/i.test(caption)) return example;
  if (change !== full + ' ' + half && change !== expanded) return example;
  const terms = prices.map(([price, reduced]) => (reduced ? discount : price));
  return { ...example, cue: illustrated ? 'Illustration' : '', after: terms.join(' + ') + ' = ' + sum };
}

function questionFormula(question = '') {
  // A chat turn flattens the original line break before a display equation.
  const inline = /^([^$\n]+?)\s+(\$\$[^$\n]+\$\$)\s*$/.exec(question);
  return displayFormula(inline ? inline[1] + '\n' + inline[2] : question);
}

function walkthrough(raw = '') {
  const symbols = [];
  let reading;
  const steps = [];
  for (const row of raw.split('\n')) {
    const line = row.trim().replace(/^[-*•]\s+/, '');
    if (!line) continue;
    if (/^Read:/i.test(line)) reading = plainText(line.slice(5));
    else if (/^Key:/i.test(line)) {
      const keys = /(?:^Key:|;)\s*`?(?:\$([^$]{1,90})\$|\\\((.{1,90}?)\\\))`?\s*(?:=|:|—)\s*/gi;
      const terms = [...line.matchAll(keys)];
      for (const [index, term] of terms.entries()) {
        const meaning = plainText(line.slice(term.index + term[0].length, terms[index + 1]?.index));
        if (meaning) symbols.push({ expression: term[1] ?? term[2], meaning });
      }
    } else if (!/^no (?:nontrivial )?(?:captured |prior |user )*(?:attempt|code)\b.*(?:provided|supplied|visible|captured)/i.test(line)) {
      steps.push(row);
    }
  }
  return { reading, symbols, walkthrough: plainText(steps.join('\n')).split('\n').filter(Boolean) };
}

export function parseStream(text: string) {
  const { fields, blocks } = readStream(text);
  const value = (key: string) => plainText(fields.get(key));
  const sources = value('sources');
  const example = sourceWave(value('example'), sources);
  const formula = displayFormula(fields.get('answer'));
  const wave = gridExample(example)?.wave;
  const diagram = wave || !!basinSteps(example);
  const detail = walkthrough(fields.get('walkthrough'));
  if (detail.walkthrough.every((step) => step.startsWith('• '))) {
    detail.walkthrough = basinSteps(example) ?? waveSteps(example) ?? detail.walkthrough;
  }
  if (formula) {
    const [cue, ...extra] = formula.cue.split(/\n{2,}/);
    formula.cue = cue;
    detail.walkthrough.push(...extra.filter(Boolean));
  }
  const cost = value('cost');
  const choices = cost.startsWith('Design trade-off:') && decisionRows(detail.walkthrough);
  const guide = choices ? constructorGuide(value('answer'), choices, blocks.get('python') ?? []) : undefined;
  const explanation = value('answer')
    ? {
        answer: value('answer'),
        formula,
        diagram,
        examples: example ? [example] : [],
        takeaway: value('takeaway'),
        ...detail,
        exampleFormula: diagram ? undefined : fareDiagram(displayFormula(fields.get('example')), sources) ?? directFare(example, sources),
        cost,
        ...(choices ? { choices: guide?.labels ?? choices, guide, walkthrough: detail.walkthrough.slice(choices.length) } : {}),
      }
    : undefined;
  return {
    question: [value('question'), sources].filter(Boolean).join('\n\n'),
    questionFormula: questionFormula(fields.get('question')),
    code: streamedCode(blocks),
    explanation,
  };
}

export function preservedDesign(answer: RemoteAnswer) {
  if (answer.status !== 'failed' || !answer.base_complete || answer.missing?.length !== 0) return false;
  return readStream(answer.text).fields.get('cost')?.trimStart().startsWith('Design trade-off:') ?? false;
}

function sections(answer: Pick<RemoteAnswer, 'steps'>, code: ReturnType<typeof parseStream>['code']) {
  const block = code?.[0];
  const steps = answer.steps;
  if (!block || !steps?.length) return code;
  const valid = steps.every(
    ({ start, end, emphasis }, i) =>
      !!steps[i].id &&
      steps.findIndex((step) => step.id === steps[i].id) === i &&
      Number.isInteger(start) &&
      Number.isInteger(end) &&
      start === (i === 0 ? 0 : steps[i - 1].end + 1) &&
      end >= start &&
      end < block.lines.length &&
      emphasis.every((line) => Number.isInteger(line) && line >= start && line <= end)
  );
  if (!valid || steps[steps.length - 1].end !== block.lines.length - 1) return code;
  return steps.map(({ id, start, end, emphasis }, i) => ({
    step: id,
    lines: block.lines.slice(start, end + 1),
    highlighted: emphasis.map((line) => line - start),
    pseudo: i === 0 ? block.pseudo : [],
  }));
}

function focusedSections(code?: readonly CodeSection[]) {
  const relevant = code?.filter((s) => s.highlighted.length);
  return relevant && relevant.length < (code?.length ?? 0) ? relevant.map((s) => s.step) : [];
}

export function destination(state: Snapshot, turn: Turn, option?: string) {
  const base = state.answers.find((a) => a.id === turn.revision);
  if (!option || base?.thread === option) return base;
  return (
    state.answers.findLast((a) => a.question === turn.id && a.thread === option && a.status === 'complete') ??
    base
  );
}

/** The journal while the answers are added to it, oldest first. */
type Projection = {
  book: Journal;
  local: Journal;
  records: ReadonlyMap<string, RemoteAnswer>;
  /** The first question of each problem. */
  roots: Map<string, string>;
  /** The thread that first answered each question. */
  bases: Map<string, string>;
};
type Prior = { answer: RemoteAnswer; turn: Turn };

function priorOf({ book, records }: Projection, answer: RemoteAnswer): Prior | undefined {
  const prior = answer.parent ? records.get(answer.parent) : undefined;
  if (!prior || !book.turns[prior.question]) return undefined;
  return { answer: prior, turn: book.turns[prior.question] };
}

/** Whether an unfinished answer would replace something that can already be read. */
function hidesFinished({ records }: Projection, answer: RemoteAnswer, old: Turn | undefined) {
  if (answer.status === 'complete' || answer.base_complete) return false;
  if (old?.code || old?.explanation) return true;
  const parent = answer.parent ? records.get(answer.parent) : undefined;
  return !!parent && parent.thread !== answer.thread;
}

function inheritedCode({ bases }: Projection, prior: Prior | undefined) {
  if (!prior) return undefined;
  const { answer, turn } = prior;
  if (answer.thread === bases.get(answer.question)) return turn.code;
  return turn.alternatives?.find((o) => o.id === answer.thread)?.code;
}

function turnOf(projection: Projection, answer: RemoteAnswer, prior: Prior | undefined): Turn {
  const { book, local, records, roots } = projection;
  const id = answer.question;
  const old = book.turns[id];
  const part = parseStream(answer.text);
  const latest = answer.sources.at(-1);
  const sources = answer.sources.map((s) => ({
    ...s,
    uri: s.uri ?? local.turns[id]?.sources.find((x) => x.id === s.id)?.uri,
  }));
  const question = part.question || latest?.text;
  if (!roots.has(answer.problem) && question) roots.set(answer.problem, question);
  const code = sections(answer, part.code) ?? inheritedCode(projection, prior);
  const followUp = !!answer.parent && records.has(answer.parent) && !answer.previous;
  return {
    id,
    revisions: [
      ...(old?.revisions ?? []),
      { id: answer.id, thread: answer.thread, text: answer.text, steps: answer.steps, sources },
    ],
    path: answer.thread,
    revision: answer.id,
    order: old?.order ?? latest?.at ?? 0,
    seen: answer.read,
    sources,
    question,
    questionFormula: part.questionFormula,
    focusSteps: followUp ? focusedSections(code) : [],
    problemTitle: roots.get(answer.problem)?.split('\n')[0],
    title: part.explanation?.answer,
    code,
    explanation: part.explanation,
  };
}

function withAlternative(book: Journal, old: Turn, turn: Turn, thread: string) {
  if (!turn.code || !turn.explanation) return book;
  const option = {
    id: thread,
    title: turn.title ?? 'Optimized',
    code: turn.code,
    explanation: turn.explanation,
    focusSteps: focusedSections(turn.code),
  };
  return update(book, turn.id, {
    revisions: turn.revisions,
    alternatives: [...(old.alternatives ?? []).filter((o) => o.id !== thread), option],
  });
}

function addAnswer(projection: Projection, answer: RemoteAnswer): Journal {
  const { book, bases } = projection;
  const id = answer.question;
  const old = book.turns[id];
  const prior = priorOf(projection, answer);
  if (answer.parent && !prior && !old) return book;
  if (hidesFinished(projection, answer, old)) return book;
  const turn = turnOf(projection, answer, prior);
  if (!bases.has(id)) bases.set(id, answer.thread);
  if (old && answer.thread !== bases.get(id)) return withAlternative(book, old, turn, answer.thread);
  if (old) return update(book, id, { ...turn, path: old.path, alternatives: old.alternatives });
  if (!prior) return start(book, turn);
  const { thread, question } = prior.answer;
  const option = bases.get(question) !== thread ? thread : undefined;
  const at = { turn: prior.turn.id, option };
  return append(book, { path: prior.turn.path, at, fork: thread !== answer.thread }, turn);
}

/** The initial server snapshot cannot contain a demo opened before pairing. */
function withDemos(book: Journal, local: Journal) {
  for (const path of local.paths) {
    if (local.turns[path.local[0]]?.sources[0]?.kind !== 'example' || book.turns[path.local[0]]) continue;
    const turns = Object.fromEntries(path.local.map((id) => [id, local.turns[id]]));
    book = { ...book, paths: [...book.paths, path], turns: { ...book.turns, ...turns } };
  }
  return book;
}

function hasOption(turn: Turn | undefined, id: string) {
  return !!turn?.alternatives?.some((o) => o.id === id);
}

/** Keeps the reader's own place and choices, or opens the path at the answer the server selected. */
function placeCursor(book: Journal, path: Path, prior: Path | undefined, requested: RemoteAnswer | undefined): Path {
  const saved = prior?.cursor;
  const choices = Object.fromEntries(
    Object.entries(prior?.choices ?? {}).filter(
      ([turn, id]) => path.local.includes(turn) && hasOption(book.turns[turn], id)
    )
  );
  if (
    saved &&
    (!saved.option || hasOption(book.turns[saved.turn], saved.option)) &&
    sequence(path).some((x) => x.turn === saved.turn)
  )
    return { ...path, choices, cursor: saved };
  if (!requested) return path;
  const target = book.turns[requested.question];
  if (target?.path !== path.id) return path;
  const option = hasOption(target, requested.thread) ? requested.thread : undefined;
  if (option) choices[target.id] = option;
  return { ...path, choices, cursor: { turn: target.id, option } };
}

function projectText(state: Snapshot, local: Journal, deltaId: string) {
  const incoming = state.answers.find(a => a.id === deltaId);
  if (!incoming || incoming.archived || (incoming.base && incoming.status !== 'complete')) return local;
  const turn = local.turns[incoming.question];
  // An in-flight root cannot change thread topology. Revisions and forks still need reconciliation.
  if (incoming.status !== 'working' || incoming.parent || incoming.previous || incoming.base ||
      turn?.revision !== incoming.id || turn.revisions?.length !== 1 || turn.alternatives?.length) return;
  const projection: Projection = { book: empty, local, records: new Map(), roots: new Map(), bases: new Map() };
  const draft = turnOf(projection, incoming, undefined);
  return update(local, turn.id, { ...draft, seen: turn.seen });
}

export function project(state: Snapshot, local: Journal, deltaId?: string): Journal {
  const partial = deltaId && projectText(state, local, deltaId);
  if (partial) return partial;
  const visible = state.answers.filter(
    (a) => !a.archived && a.status !== 'unavailable' && (!a.base || a.status === 'complete')
  );
  const records = new Map(visible.map((a) => [a.id, a]));
  const projection: Projection = { book: empty, local, records, roots: new Map(), bases: new Map() };
  for (const answer of visible) projection.book = addAnswer(projection, answer);
  const book = withDemos(projection.book, local);
  const requested = state.selected ? records.get(state.selected) : undefined;
  const target = requested && book.turns[requested.question];
  const active =
    book.paths.find((p) => p.id === local.active) ??
    book.paths.find((p) => p.id === target?.path) ??
    book.paths.at(-1);
  if (!active) return empty;
  const paths = book.paths.map((p) =>
    placeCursor(book, p, local.paths.find((x) => x.id === p.id), requested)
  );
  const held = Object.fromEntries(
    Object.entries(local.held ?? {}).filter(([, revision]) => records.has(revision))
  );
  return { ...book, paths, active: active.id, held };
}

export function readingKey(pos: Position) {
  return pos.turn + '/' + (pos.option ?? '');
}

export function readingVersion(book: Journal, pos: Position) {
  const latest = solution(book, pos);
  const held = book.held?.[readingKey(pos)];
  const revisions = latest.revisions ?? [];
  const i = revisions.findIndex((r) => r.id === held);
  if (i < 0 || latest.revision === held) return { answer: latest, update: undefined };
  const source = revisions[i];
  const content = parseStream(source.text);
  const answer: Turn = {
    ...latest,
    ...content,
    title: content.explanation?.answer,
    code: sections(source, content.code) ?? latest.code,
    sources: source.sources,
    revision: source.id,
    revisions: revisions.slice(0, i + 1),
  };
  return { answer, update: latest.revision };
}
