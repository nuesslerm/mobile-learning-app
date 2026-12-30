import type { Delivery } from '../domain/ports';
import { InputError } from '@lib/app-platform';
import {
  project,
  readingKey,
  readingVersion,
  destination,
  type Snapshot,
  type ProblemFeed,
} from '../domain/problems';
import { readerDiscussion } from '@lib/app-platform';
import { useLifetime } from '@lib/effects';
import { Logger } from '@lib/logging';
import { useRef, useState } from 'react';
import {
  contextText,
  orderedSources,
  amend,
  append,
  empty,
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
  problem?: string;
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
  openProblems,
  restore,
  connect,
  infer,
  generate,
  saved,
  save,
  photos,
  pasteSource,
  record,
  pasteButton,
  clipboard,
}: ReaderPorts) {
  const [book, setBook] = useState(empty);
  const current = useRef(empty);
  const connection = useRef<Connection | undefined>(undefined);
  const feed = useRef<ProblemFeed | undefined>(undefined);
  const remote = useRef<Snapshot | undefined>(undefined);
  const [paired, setPaired] = useState(false);
  const [delivery, setDelivery] = useState<Delivery>();
  const [message, setMessage] = useState('');
  const [jobs, setJobs] = useState<Job[]>([]);
  const [failed, setFailed] = useState<Job[]>([]);
  const controllers = useRef(new Map<string, AbortController>());
  const disposers = useRef(new Set<() => void>());
  const path = book.paths.find((p) => p.id === book.active);
  const cursor = path?.cursor;
  const view = cursor ? readingVersion(book, cursor) : undefined;
  const answer = view?.answer;
  const selected = answer && remote.current && destination(remote.current, answer, cursor?.option);
  const currentProblem = remote.current?.answers.find((a) => a.id === answer?.revision)?.problem;
  const relevant = (job: Job) => !job.problem || job.problem === currentProblem;
  function change(next: Journal) {
    current.current = next;
    setBook(next);
    if (connection.current) save(connection.current, next);
  }
  function holdRevision() {
    if (!cursor || !answer?.revisions?.length || !remote.current) return;
    const key = readingKey(cursor);
    const latest = current.current;
    if (latest.held?.[key] === answer.revision) return;
    change({ ...latest, held: { ...latest.held, [key]: answer.revision } });
  }
  function showUpdate() {
    if (!cursor || !view?.update) return;
    const held = { ...current.current.held };
    delete held[readingKey(cursor)];
    change({ ...current.current, held });
    feed.current?.select(view.update);
  }
  function select(id: string, position?: Origin['at']) {
    const next = visit(current.current, id, position);
    change(next);
    const at = next.paths.find((p) => p.id === id)?.cursor;
    if (!at || !remote.current) return;
    const target = destination(remote.current, readingVersion(next, at).answer, at.option);
    if (target) feed.current?.select(target.id);
  }
  function follow(pair: Connection) {
    feed.current?.close();
    remote.current = undefined;
    feed.current = openProblems?.(
      pair,
      (state) => {
        if (connection.current !== pair) return;
        const incoming = state.answers.find((a) => a.id === state.selected);
        const switched =
          remote.current &&
          incoming &&
          !incoming.parent &&
          !remote.current.answers.some((a) => a.id === incoming.id);
        remote.current = state;
        const next = project(state, switched ? { ...current.current, active: '' } : current.current);
        change(next);
        const superseded = new Set(
          state.answers.filter((a) => a.status !== 'unavailable').map((a) => a.previous)
        );
        const tasks = state.answers
          .filter(
            (a) =>
              !superseded.has(a.id) &&
              !a.archived &&
              (a.status !== 'complete' || !!a.missing?.length) &&
              a.status !== 'unavailable' &&
              !a.base
          )
          .map((a) => ({
            id: a.id,
            problem: a.problem,
            pair,
            inputs: a.sources,
            order: a.sources.at(-1)?.at ?? 0,
            status: a.status,
          }));
        setJobs(tasks.filter((j) => j.status === 'working'));
        setFailed(tasks.filter((j) => j.status !== 'working'));
      },
      setMessage,
      setDelivery
    );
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
        follow(pair);
      })
      .catch(() => {
        Logger.warn('reader.restore_failed');
      });
    return () => {
      live = false;
      feed.current?.close();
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
      follow(next);
      return true;
    } catch {
      Logger.warn('reader.pair_failed');
      setMessage('Could not pair. Check the address and invitation.');
      return false;
    }
  }
  const exampleSource = answer?.sources[0];
  const demo =
    exampleSource?.kind === 'example'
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
        change(
          update(current.current, root, {
            question,
            problemTitle: task.problemTitle,
            attempt: task.attempt,
          })
        );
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
  function submit(inputs: Evidence[], mode: 'new' | 'fork' | 'continue', pseudo = false) {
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
    if (feed.current) {
      const target = prior && selected;
      const fromExample = prior?.sources[0]?.kind === 'example';
      const parent = fromExample ? undefined : target?.id ?? prior?.revision;
      const revise = mode === 'continue' && fresh.every((s) => s.kind === 'image');
      void feed.current
        .submit({
          id,
          parent,
          pseudo,
          mode: !prior || fromExample ? 'new' : revise ? 'revise' : mode,
          sources: fromExample
            ? [{ id: 'example-' + order, kind: 'chat', at: order - 1, text: contextText(prior) }, ...fresh]
            : fresh,
        })
        .catch((error) => {
          Logger.withError(error).warn('reader.capture_failed');
          setDelivery(undefined);
          setMessage('Could not save this capture.');
        });
      return true;
    }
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
    change({
      paths,
      turns,
      active: book.active === id ? (previous?.id ?? '') : book.active,
    });
  }
  function text(
    value: string,
    mode: 'new' | 'fork' | 'continue',
    kind: 'chat' | 'speech' = 'chat',
    pseudo = false
  ) {
    const at = serial();
    if (value.trim()) submit([{ id: 'text-' + at, text: value, kind, at }], mode, pseudo);
  }
  async function paste(kind: 'address' | 'text', pasted?: string) {
    setMessage('');
    try {
      const value = (await clipboard(kind, pasted)).trim();
      if (value) return value;
      setMessage('Copy some text first.');
    } catch (error) {
      Logger.warn('reader.paste_failed');
      setMessage(
        error instanceof InputError ? error.message : kind === 'address'
          ? 'Use an HTTPS address or a local RCA server.'
          : 'Could not paste. Check clipboard access.'
      );
    }
    return '';
  }
  async function pick(mode: 'new' | 'fork' | 'continue', pseudo = false, source: 'photos' | 'camera' | 'clipboard' = 'photos') {
    const auth = connection.current;
    if (!auth) return false;
    setMessage('');
    try {
      const inputs = source === 'clipboard' ? await pasteSource?.(auth.scope) : await photos(auth.scope, source);
      if (!inputs?.length || connection.current !== auth) return false;
      return submit(inputs, mode, pseudo);
    } catch (error) {
      Logger.warn('reader.capture_input_failed');
      setMessage(error instanceof InputError ? error.message : 'Unable to read this input. Try again.');
      return false;
    }
  }
  function share() {
    if (!answer) return;
    if (!cursor || !path) return;
    if (feed.current) {
      if (remote.current) return destination(remote.current, answer, cursor.option)?.thread;
      return;
    }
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
            {
              ...blank(id, at, [...answer.sources, { id, kind: 'chat', text: question, at }]),
              ...output,
            }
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
    holdRevision,
    showUpdate: view?.update ? showUpdate : undefined,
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
    record,
    pasteButton,
    dictate: feed.current
      ? (uri: string, mode: 'new' | 'fork' | 'continue', pseudo: boolean) => {
          const at = serial();
          return submit(
            [
              {
                id: 'voice-' + at,
                at,
                kind: 'speech',
                text: 'Voice question',
                uri,
              },
            ],
            mode,
            pseudo
          );
        }
      : undefined,
    share,
    message,
    delivery,
    retryDelivery() {
      setMessage('');
      feed.current?.retryDelivery?.();
    },
    showMessage: setMessage,
    dismissMessage: () => setMessage(''),
    failed: failed.filter(relevant),
    jobs: jobs.filter(relevant),
    canCancel: !openProblems,
    retry: (job: Job) => (feed.current ? feed.current.retry(job.id) : run(job)),
    cancel,
  };
}
