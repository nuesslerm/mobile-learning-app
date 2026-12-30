import { readerDiscussion } from '@lib/app-platform';
import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';
import {
  orderedSources,
  amend,
  append,
  empty,
  solution,
  start,
  update,
  visit,
  type Journal,
  type Turn,
  type Origin,
  type Evidence,
} from '../domain/journal';
import type { Approach } from '../domain/answer';
import type { Connection, ReaderPorts } from '../domain/ports';

import { discuss, discussionAnswer } from '../domain/discussion';

type Job = {
  id: string;
  origin?: Origin;
  prior?: Turn;
  pair: Connection;
  inputs: Evidence[];
  order: number;
  root?: string;
  previousPath?: string;
};
let clock = 0;
function serial() {
  clock = Math.max(Date.now(), clock + 1);
  return clock;
}
function blank(id: string, order: number, sources: Evidence[]): Turn {
  return { id, path: id, order, seen: false, revision: id, sources };
}
export function useJournal({
  demos,
  restore,
  connect,
  infer,
  generate,
  saved,
  save,
  photos,
  clipboard,
}: ReaderPorts) {
  const [book, setBook] = useState(empty);
  const current = useRef(empty);
  const connection = useRef<Connection | undefined>(undefined);
  const [paired, setPaired] = useState(false);
  const [message, setMessage] = useState('');
  const [jobs, setJobs] = useState<Job[]>([]);
  const [failed, setFailed] = useState<Job[]>([]);
  const controllers = useRef(new Map<string, AbortController>());
  const disposers = useRef(new Set<() => void>());
  const path = book.paths.find((p) => p.id === book.active);
  const cursor = path?.cursor;
  const answer = cursor ? solution(book, cursor) : undefined;
  function change(next: Journal) {
    current.current = next;
    setBook(next);
    if (connection.current) save(connection.current, next);
  }
  function select(id: string, position?: Origin['at']) {
    change(visit(current.current, id, position));
  }
  useLifetime(() => {
    let live = true;
    void restore()
      .then(async (pair) => {
        if (!live || !pair) return;
        const previous = await saved(pair);
        if (!live || current.current !== empty || connection.current) return;
        connection.current = pair;
        setPaired(true);
        if (previous) {
          current.current = previous;
          setBook(previous);
        }
      })
      .catch(() => {
        Logger.warn('reader.restore_failed');
      });
    return () => {
      live = false;
      disposers.current.forEach((f) => f());
      controllers.current.forEach((c) => c.abort());
      readerDiscussion.reset();
    };
  });
  async function pair(url: string, code: string) {
    try {
      const next = await connect(url, code);
      controllers.current.forEach((c) => c.abort());
      disposers.current.forEach((f) => f());
      readerDiscussion.reset();
      const firstConnection = !connection.current;
      connection.current = next;
      setPaired(true);
      setFailed([]);
      setJobs([]);
      setMessage('');
      change(firstConnection ? current.current : empty);
      return true;
    } catch {
      Logger.warn('reader.pair_failed');
      setMessage('Could not pair. Check the address and invitation.');
      return false;
    }
  }
  const exampleSource = answer?.sources[0];
  const demo = exampleSource?.kind === 'example'
    ? demos.find((entry) => entry.evidence === exampleSource.text)
    : undefined;
  const nextDemo = demos.find((entry) => entry !== demo) ?? demos[0];
  function sample() {
    const order = serial(),
      id = 'example-' + order;
    change(
      start(current.current, {
        ...blank(id, order, [{ id, kind: 'example', at: order, text: nextDemo.evidence }]),
        problemTitle: nextDemo.title,
      })
    );
    disposers.current.add(nextDemo.source.start((part) => change(update(current.current, id, part))));
  }
  function example(second: boolean, fork: boolean) {
    if (!demo || !answer || !path || !cursor) return;
    const order = serial(),
      id = 'example-' + order;
    const part = demo.followup(cursor.option ? { ...answer, alternatives: [] } : answer, second);
    change(
      append(
        current.current,
        { path: path.id, at: cursor, fork },
        {
          ...blank(id, order, [...answer.sources, { id, kind: 'example', at: order, text: part.question }]),
          ...part,
        }
      )
    );
  }
  async function run(job: Job) {
    const { id, origin, prior, inputs, pair: auth, order, root } = job;
    if (controllers.current.has(id)) return;
    const control = new AbortController();
    const { signal } = control;
    controllers.current.set(id, control);
    setJobs((list) => [...list, job]);
    setFailed((list) => list.filter((j) => j.id !== id));
    setMessage('');
    const sources = orderedSources(prior?.sources ?? [], inputs);
    try {
      const task = await infer(auth, prior, sources, signal);
      if (signal.aborted) return;
      const question = [
        task.question,
        ...task.assumptions.filter((a) => !task.question.toLowerCase().includes(a.toLowerCase())).slice(0, 2),
      ].join('\n');
      if (root && current.current.turns[root]?.order === order)
        change(update(current.current, root, { question, problemTitle: task.problemTitle, attempt: task.attempt }));
      const improvements = origin?.at.option
        ? []
        : [1, 2].filter((i) => !task.strategies.length || task.strategies[i]);
      const prompt = task.attempt
        ? question +
          '\nAssess the captured attempt separately before explaining your answer. Captured attempt:\n' +
          task.attempt
        : question;
      const generateOne = (level: number) =>
        generate(
          auth,
          prior,
          prompt,
          level,
          signal,
          origin?.at.option ? 'Retain the selected optimized algorithm' : task.strategies[level]
        );
      const base = generateOne(0);
      const extra = Promise.allSettled(improvements.map(generateOne));
      const otherReadings = Promise.allSettled(
        (task.alternates ?? []).map((q) => generate(auth, prior, q, 0, signal))
      );
      const result = await base;
      if (signal.aborted) return;
      const revise = prior && origin && !origin.fork && !origin.at.option && task.kind === 'context';
      const turnId = root ?? (revise ? prior.id : id);
      const focusSteps = origin ? result.focusSteps : undefined;
      const turn = {
        ...blank(turnId, order, sources),
        attempt: task.attempt,
        problemTitle: task.problemTitle || prior?.problemTitle,
        title: result.title,
        question,
        code: result.code,
        explanation: result.explanation,
        focusSteps,
        revision: id,
      };
      if (root || revise) change(amend(current.current, turn));
      else if (origin) change(append(current.current, origin, turn));
      const alternatives: Approach[] = [];
      const signature = (a: typeof result) =>
        a.code
          .flatMap((s) => s.lines)
          .map((l) => l.trim())
          .filter((l) => l && !l.startsWith('#'))
          .join('\n');
      const known = new Set([signature(result)]);
      for (const item of await extra) {
        if (
          item.status !== 'fulfilled' ||
          known.has(signature(item.value)) ||
          alternatives.some((a) => a.title === item.value.title)
        )
          continue;
        known.add(signature(item.value));
        alternatives.push({ ...item.value, id: 'opt-' + alternatives.length });
      }
      if (!signal.aborted && current.current.turns[turnId]?.revision === id)
        change(update(current.current, turnId, { alternatives }));
      for (const [i, reply] of (await otherReadings).entries()) {
        const parent = current.current.turns[turnId];
        if (reply.status !== 'fulfilled' || signal.aborted || parent?.revision !== id) continue;
        const fork = blank(id + '-reading-' + i, order, sources);
        change(
          append(
            current.current,
            { path: parent.path, at: { turn: turnId }, fork: true },
            { ...fork, ...reply.value, question: task.alternates?.[i] }
          )
        );
      }
    } catch {
      if (!signal.aborted && (!root || current.current.turns[root]?.order === order)) {
        control.abort();
        Logger.warn('reader.generation_failed');
        setFailed((list) => [...list, job]);
      }
    } finally {
      controllers.current.delete(id);
      setJobs((list) => list.filter((j) => j.id !== id));
    }
  }
  function submit(inputs: Evidence[], mode: 'new' | 'fork' | 'continue') {
    const auth = connection.current;
    if (!auth || !inputs.length) return false;
    const prior = mode === 'new' ? undefined : answer;
    const inFlight =
      mode === 'continue'
        ? jobs
            .filter(
              (j) =>
                !j.origin?.fork &&
                j.origin?.path === path?.id &&
                j.origin?.at.turn === cursor?.turn &&
                j.origin?.at.option === cursor?.option
            )
            .flatMap((j) => j.inputs.filter((s) => s.kind === 'image'))
        : [];
    const ids = new Set(orderedSources(prior?.sources ?? [], inFlight).map((s) => s.id));
    const fresh = inputs.filter((s) => {
      if (ids.has(s.id)) return false;
      ids.add(s.id);
      return true;
    });
    if (!fresh.length) {
      setMessage('These sources are already included.');
      return false;
    }
    const order = serial(),
      id = 'turn-' + order;
    const origin = prior && path && cursor ? { path: path.id, at: cursor, fork: mode === 'fork' } : undefined;
    const root = origin ? undefined : id;
    if (root) change(start(current.current, blank(root, order, fresh)));
    void run({
      id,
      inputs: orderedSources(inFlight, fresh),
      order,
      origin,
      prior,
      root,
      previousPath: path?.id,
      pair: auth,
    });
    return true;
  }
  function cancel(id: string) {
    const job = jobs.find((item) => item.id === id);
    controllers.current.get(id)?.abort();
    setJobs((list) => list.filter((item) => item.id !== id));
    const book = current.current;
    if (!job?.root || book.turns[id]?.code || book.turns[id]?.revision !== id) return;
    if (jobs.some((item) => item.origin?.at.turn === id)) return;
    if (book.paths.some((p) => p.parent?.turn === id || (p.id === id && p.local.length > 1))) return;
    const paths = book.paths.filter((p) => p.id !== id);
    const previous = paths.find((p) => p.id === job.previousPath) ?? paths.at(-1);
    const turns = { ...book.turns };
    delete turns[id];
    setFailed((list) => list.filter((item) => item.origin?.at.turn !== id));
    change({ paths, turns, active: book.active === id ? previous?.id ?? '' : book.active });
  }
  function text(value: string, mode: 'new' | 'fork' | 'continue', kind: 'chat' | 'speech' = 'chat') {
    const at = serial();
    if (value.trim()) submit([{ id: 'text-' + at, text: value, kind, at }], mode);
  }
  async function paste(kind: 'address' | 'text') {
    setMessage('');
    try {
      const value = (await clipboard(kind)).trim();
      if (value) return value;
      setMessage('Copy some text first.');
    } catch {
      Logger.warn('reader.paste_failed');
      setMessage(kind === 'address' ? 'Copy the HTTPS address of your RCA server.' : 'Could not paste. Check clipboard access.');
    }
    return '';
  }
  async function pick(mode: 'new' | 'fork' | 'continue') {
    const auth = connection.current;
    if (!auth) return;
    try {
      const inputs = await photos(auth.scope);
      return connection.current === auth && submit(inputs, mode);
    } catch {
      Logger.warn('reader.photos_failed');
      setMessage('Unable to read photos.');
      return false;
    }
  }
  function share() {
    if (!answer) return;
    if (!cursor || !path) return;
    const pair = connection.current;
    readerDiscussion.set({
      text: discuss(answer),
      receive: (question, body) => {
        if (connection.current !== pair) return true;
        const output = discussionAnswer(answer, question, body);
        if (!output) return false;
        const at = serial(),
          id = 'chat-' + at;
        change(
          append(
            current.current,
            { path: path.id, at: cursor, fork: false },
            { ...blank(id, at, [...answer.sources, { id, kind: 'chat', text: question, at }]), ...output }
          )
        );
        return true;
      },
    });
  }
  return {
    book,
    path,
    cursor,
    answer,
    select,
    demo,
    nextDemo,
    sample,
    example,
    pair,
    paired,
    text,
    paste,
    pick,
    share,
    message,
    dismissMessage: () => setMessage(''),
    failed,
    jobs,
    retry: run,
    cancel,
  };
}
