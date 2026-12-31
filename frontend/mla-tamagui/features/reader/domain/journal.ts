import type { ReaderAnswer } from './answer';

export type Evidence = {
  id: string;
  at: number;
  kind: 'image' | 'ax' | 'chat' | 'speech' | 'example';
  desktop?: {
    requested: 'ax' | 'screenshot' | 'hybrid';
    sequence: number;
    ax?: {
      scope: 'document' | 'visible';
      blocks: { role: string; text: string }[];
    };
  };
  text: string;
  uri?: string;
};
export type Position = { turn: string; option?: string };
export type Revision = {
  id: string;
  thread: string;
  steps?: { id: string; start: number; end: number; emphasis: number[] }[];
  text: string;
  sources: Evidence[];
};
export type Turn = ReaderAnswer & {
  revisions?: Revision[];
  attempt?: string;
  id: string;
  path: string;
  order: number;
  seen: boolean;
  sources: Evidence[];
  revision: string;
  focusSteps?: readonly string[];
};
export type Path = {
  id: string;
  parent?: Position;
  prefix: Position[];
  local: string[];
  cursor: Position;
  choices?: Record<string, string>;
};
export type Journal = {
  paths: Path[];
  turns: Record<string, Turn>;
  active: string;
  held?: Record<string, string>;
};
export const empty: Journal = { paths: [], turns: {}, active: '' };
export function sequence(path: Path): Position[] {
  return [
    ...path.prefix,
    ...path.local.map((turn) => {
      const option = path.choices?.[turn];
      return option ? { turn, option } : { turn };
    }),
  ];
}
/** Where the reader is in a path, and which answers there are still unread. */
export function progress(book: Journal, path: Path | undefined, cursor: Position | undefined) {
  const steps = path ? sequence(path) : [];
  const index = steps.findIndex((s) => s.turn === cursor?.turn);
  const replies = book.paths.filter(
    (p) =>
      cursor &&
      p.parent?.turn === cursor.turn &&
      p.parent.option === cursor.option &&
      !book.turns[p.local[0]].seen &&
      !steps.some((step) => step.turn === p.local[0])
  );
  const unread = steps.filter((p) => !book.turns[p.turn].seen).length + replies.length;
  return { steps, index, replies, unread };
}

export function solution(book: Journal, pos: Position) {
  const turn = book.turns[pos.turn];
  const option = turn.alternatives?.find((a) => a.id === pos.option);
  const revisions = turn.revisions?.filter(
    (r) => r.thread === (option?.id ?? turn.revisions?.find((v) => v.id === turn.revision)?.thread)
  );
  const latest = revisions?.at(-1);
  return {
    ...turn,
    revisions,
    revision: latest?.id ?? turn.revision,
    sources: latest?.sources ?? turn.sources,
    ...(option
      ? {
          code: option.code,
          explanation: option.explanation,
          focusSteps: option.focusSteps,
        }
      : {}),
  };
}
export function visit(book: Journal, id: string, position?: Position): Journal {
  const path = book.paths.find((p) => p.id === id);
  if (!path) return book;
  const cursor = position ?? path.cursor;
  const turn = book.turns[cursor.turn];
  const choices = { ...path.choices };
  if (path.local.includes(cursor.turn)) {
    if (cursor.option) choices[cursor.turn] = cursor.option;
    else delete choices[cursor.turn];
  }
  return {
    ...book,
    active: id,
    paths: book.paths.map((p) => (p === path ? { ...p, cursor, choices } : p)),
    turns: { ...book.turns, [turn.id]: { ...turn, seen: true } },
  };
}
export function start(book: Journal, turn: Turn): Journal {
  const path = {
    id: turn.path,
    local: [turn.id],
    prefix: [],
    cursor: { turn: turn.id },
  };
  return {
    ...book,
    active: path.id,
    paths: [...book.paths, path],
    turns: { ...book.turns, [turn.id]: { ...turn, seen: true } },
  };
}
export function update(book: Journal, id: string, change: Partial<Turn>): Journal {
  const turn = book.turns[id];
  if (!turn) return book;
  return { ...book, turns: { ...book.turns, [id]: { ...turn, ...change } } };
}
export type Origin = { path: string; at: Position; fork: boolean };
export function append(book: Journal, origin: Origin, turn: Turn): Journal {
  const path = book.paths.find((p) => p.id === origin.path);
  if (!path || book.turns[turn.id]) return book;
  // A local reading preference never changes the ancestry of a captured question.
  const seq = sequence({ ...path, choices: undefined });
  const index = seq.findIndex((x) => x.turn === origin.at.turn);
  if (index < 0) return book;
  const branch = origin.fork || origin.at.option !== seq[index].option;
  const turns = {
    ...book.turns,
    [turn.id]: { ...turn, path: branch ? turn.id : path.id },
  };
  if (branch) {
    const fork: Path = {
      id: turn.id,
      parent: origin.at,
      prefix: [...seq.slice(0, index), origin.at],
      local: [turn.id],
      cursor: { turn: turn.id },
    };
    return { ...book, turns, paths: [...book.paths, fork] };
  }
  const local = [...path.local, turn.id].sort((a, b) => turns[a].order - turns[b].order);
  return {
    ...book,
    turns,
    paths: book.paths.map((p) => (p === path ? { ...p, local } : p)),
  };
}
export function hasFork(book: Journal, pos: Position) {
  return (
    (!pos.option && !!book.turns[pos.turn]?.alternatives?.length) ||
    book.paths.some((p) => p.parent?.turn === pos.turn && p.parent.option === pos.option)
  );
}
export function orderedSources(...sets: Evidence[][]) {
  const distinct = new Map<string, Evidence>();
  for (const item of sets.flat()) if (!distinct.has(item.id)) distinct.set(item.id, item);
  return [...distinct.values()].sort((a, b) => a.at - b.at);
}

export function amend(book: Journal, replacement: Turn) {
  const previous = book.turns[replacement.id];
  if (!previous || previous.order > replacement.order) return book;
  const sources = orderedSources(previous.sources, replacement.sources);
  return update(book, previous.id, {
    ...replacement,
    path: previous.path,
    seen: previous.seen,
    sources,
    alternatives: [],
  });
}

export function contextText(turn: Turn) {
  const e = turn.explanation;
  return [
    turn.question,
    turn.attempt ? 'Captured attempt\n' + turn.attempt : '',
    e?.answer,
    ...(e?.examples ?? []),
    e?.takeaway,
    ...(e?.walkthrough ?? []),
    e?.cost,
    '~~~python',
    ...(turn.code ?? []).map((s) => s.lines.join('\n')),
    '~~~',
    '~~~text',
    ...(turn.code ?? []).map((s) => s.pseudo?.join('\n')),
    '~~~',
    'Sources ' + turn.sources.map((s) => s.id).join(', '),
  ].join('\n');
}
