import { z } from 'zod';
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
  type Turn,
} from './journal';

const source = z.object({
  id: z.string(),
  kind: z.enum(['image', 'chat', 'speech']),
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

export function parseStream(text: string) {
  const fields = new Map<string, string>();
  const blocks = new Map<string, string[]>();
  let section = '',
    block = '';
  for (const line of text.split('\n')) {
    const fence = /^\s*(?:```|~~~)([\w-]*)\s*$/.exec(line);
    if (fence && block) {
      block = '';
      continue;
    }
    if (block) {
      if (!/^`{1,2}$/.test(line)) blocks.get(block)?.push(line);
      continue;
    }
    if (fence && section === 'code') {
      block =
        fence[1]
          .toLowerCase()
          .replace('python3', 'python')
          .replace(/^(text|pseudo|plaintext)$/, 'pseudocode') ||
        (blocks.has('python') ? 'pseudocode' : 'python');
      blocks.set(block, []);
      continue;
    }
    const name = /^##\s+(Question|Answer|Code|Example|Takeaway|Walkthrough|Cost)\s*$/i.exec(line);
    if (name) {
      section = name[1].toLowerCase();
      continue;
    }
    if (!section || /^#{1,2}(?: [A-Za-z]*)?$/.test(line)) continue;
    fields.set(section, (fields.get(section) ?? '') + line + '\n');
  }
  const value = (key: string) =>
    (fields.get(key)?.trim() ?? '')
      .replace(/`([^`\n]+)`/g, '$1')
      .replace(/\*\*([^*\n]+)\*\*/g, '$1')
      .replace(/^\s*\|(?:\s*:?-{2,}:?\s*\|)+\s*$/gm, '')
      .replace(/^\|(.+)\|[ \t]*$/gm, (_, row: string) => row.split('|').map((cell) => cell.trim()).join('  ·  '))
      .replace(/\n{3,}/g, '\n\n');
  const lines = blocks.get('python');
  while (lines?.length && !lines.at(-1)?.trim()) lines.pop();
  const pseudo = blocks.get('pseudocode');
  const code =
    lines?.length || pseudo?.length
      ? [
          {
            step: 'solution',
            lines: lines ?? [],
            pseudo,
            highlighted: (lines ?? []).flatMap((line, index) =>
              line.trimStart().startsWith('#') ? [index] : []
            ),
          },
        ]
      : undefined;
  const explanation = value('answer')
    ? {
        answer: value('answer'),
        examples: value('example') ? [value('example')] : [],
        takeaway: value('takeaway'),
        walkthrough: value('walkthrough').split('\n').filter(Boolean),
        cost: value('cost'),
      }
    : undefined;
  return { question: value('question'), code, explanation };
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

export function project(state: Snapshot, local: Journal): Journal {
  let book = empty;
  const visible = state.answers.filter(
    (a) => !a.archived && a.status !== 'unavailable' && (!a.base || a.status === 'complete')
  );
  const records = new Map(visible.map((a) => [a.id, a]));
  const roots = new Map<string, string>();
  const bases = new Map<string, string>();
  for (const a of visible) {
    const prior = a.parent ? records.get(a.parent) : undefined;
    const previous = prior ? book.turns[prior.question] : undefined;
    const part = parseStream(a.text);
    const id = a.question;
    const old = book.turns[id];
    if (a.parent && !previous && !old) continue;
    if (
      a.status !== 'complete' &&
      !a.base_complete &&
      (old?.code || old?.explanation || (prior && prior.thread !== a.thread))
    )
      continue;
    const original = local.turns[id];
    const sources = a.sources.map((s) => ({
      ...s,
      uri: s.uri ?? original?.sources.find((x) => x.id === s.id)?.uri,
    }));
    const question = part.question || a.sources.at(-1)?.text;
    if (!roots.has(a.problem) && question) roots.set(a.problem, question);
    const code =
      sections(a, part.code) ??
      (prior && previous && prior.thread !== bases.get(prior.question)
        ? previous.alternatives?.find((o) => o.id === prior.thread)?.code
        : previous?.code);
    const revisions = [
      ...(old?.revisions ?? []),
      { id: a.id, thread: a.thread, text: a.text, steps: a.steps, sources },
    ];
    const turn: Turn = {
      id,
      revisions,
      path: a.thread,
      revision: a.id,
      order: old?.order ?? a.sources.at(-1)?.at ?? 0,
      seen: a.read,
      sources,
      question,
      focusSteps: prior && !a.previous ? focusedSections(code) : [],
      problemTitle: roots.get(a.problem)?.split('\n')[0],
      title: part.explanation?.answer,
      code,
      explanation: part.explanation,
    };
    if (!bases.has(id)) bases.set(id, a.thread);
    if (old && a.thread !== bases.get(id)) {
      if (turn.code && turn.explanation) {
        const option = {
          id: a.thread,
          title: turn.title ?? 'Optimized',
          code: turn.code,
          explanation: turn.explanation,
          focusSteps: focusedSections(turn.code),
        };
        book = update(book, id, {
          revisions,
          alternatives: [...(old.alternatives ?? []).filter((o) => o.id !== a.thread), option],
        });
      }
    } else if (old) {
      book = update(book, id, {
        ...turn,
        path: old.path,
        alternatives: old.alternatives,
      });
    } else if (previous && prior) {
      const option = bases.get(prior.question) !== prior.thread ? prior.thread : undefined;
      book = append(
        book,
        {
          path: previous.path,
          at: { turn: previous.id, option },
          fork: prior.thread !== a.thread,
        },
        turn
      );
    } else book = start(book, turn);
  }
  // The initial server snapshot cannot contain a demo opened before pairing.
  for (const path of local.paths) {
    if (local.turns[path.local[0]]?.sources[0]?.kind !== 'example' || book.turns[path.local[0]]) continue;
    const turns = Object.fromEntries(path.local.map((id) => [id, local.turns[id]]));
    book = { ...book, paths: [...book.paths, path], turns: { ...book.turns, ...turns } };
  }
  const requested = state.selected ? records.get(state.selected) : undefined;
  const target = requested ? book.turns[requested.question] : undefined;
  const active =
    book.paths.find((p) => p.id === local.active) ??
    book.paths.find((p) => p.id === target?.path) ??
    book.paths.at(-1);
  if (!active) return empty;
  const paths = book.paths.map((p) => {
    const prior = local.paths.find((x) => x.id === p.id);
    const saved = prior?.cursor;
    const choices = Object.fromEntries(
      Object.entries(prior?.choices ?? {}).filter(([turn, id]) =>
        p.local.includes(turn) && book.turns[turn].alternatives?.some((o) => o.id === id)
      )
    );
    if (
      saved &&
      (!saved.option || book.turns[saved.turn]?.alternatives?.some((o) => o.id === saved.option)) &&
      sequence(p).some((x) => x.turn === saved.turn)
    )
      return { ...p, choices, cursor: saved };
    if (target?.path === p.id && requested) {
      const option = target.alternatives?.find((a) => a.id === requested.thread)?.id;
      if (option) choices[target.id] = option;
      return { ...p, choices, cursor: { turn: target.id, option } };
    }
    return p;
  });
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
