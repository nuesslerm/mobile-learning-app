import type { Delivery, Deployment } from '../domain/ports';
import { InputError } from '@lib/app-platform';
import {
  project,
  preservedDesign,
  readingKey,
  readingVersion,
  destination,
  type Snapshot,
  type ProblemFeed,
  type Submission,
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
import { distinctApproaches, improvementLevels, promptOf, questionOf } from '../domain/generation';
import type { Connection, PairMethod, ReaderPorts } from '../domain/ports';
import { useReader } from './useCases';

import { discuss, discussionAnswer } from '../domain/discussion';

type Job = {
  id: string;
  attempt?: string;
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
function newEvidence(inputs: Evidence[], known: Evidence[]) {
  const ids = new Set(known.map((s) => s.id));
  return inputs.filter((s) => {
    if (ids.has(s.id)) return false;
    ids.add(s.id);
    return true;
  });
}
type Inferred = Awaited<ReturnType<ReaderPorts['infer']>>;
type Generated = Awaited<ReturnType<ReaderPorts['generate']>>;
type Capture = {
  id: string;
  order: number;
  prior?: Turn;
  fresh: Evidence[];
  mode: 'new' | 'fork' | 'continue';
  pseudo: boolean;
};

export function useJournal() {
  const { run, demos, pasteButton, followsProblems, defaultServer } = useReader();
  const [book, setBook] = useState(empty);
  const current = useRef(empty);
  const connection = useRef<Connection | undefined>(undefined);
  const feed = useRef<ProblemFeed | undefined>(undefined);
  const remote = useRef<Snapshot | undefined>(undefined);
  const [paired, setPaired] = useState(false);
  const [paused, setPaused] = useState<Connection>();
  const [deployment, setDeployment] = useState<Deployment>();
  const [online, setOnline] = useState(false);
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
    if (connection.current) run({ kind: 'SaveJournal', pair: connection.current, book: next });
  }
  function tellSelected(id: string) {
    if (feed.current) run({ kind: 'SelectAnswer', feed: feed.current, id });
  }
  function unfollow() {
    if (feed.current) run({ kind: 'UnfollowProblems', feed: feed.current });
    feed.current = undefined;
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
    tellSelected(view.update);
  }
  function select(id: string, position?: Origin['at']) {
    const next = visit(current.current, id, position);
    change(next);
    const at = next.paths.find((p) => p.id === id)?.cursor;
    if (!at || !remote.current) return;
    const target = destination(remote.current, readingVersion(next, at).answer, at.option);
    if (target) tellSelected(target.id);
  }
  function follow(pair: Connection) {
    unfollow();
    remote.current = undefined;
    setDeployment(undefined);
    setOnline(false);
    feed.current = run({
      kind: 'FollowProblems',
      pair,
      receive: (state, deltaId) => {
        if (connection.current !== pair) return;
        if (!deltaId) setOnline(true);
        if (deltaId) {
          remote.current = state;
          current.current = project(state, current.current, deltaId);
          setBook(current.current);
          return;
        }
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
              !preservedDesign(a) &&
              a.status !== 'unavailable' &&
              !a.base
          )
          .map((a) => ({
            id: a.id,
            problem: a.problem,
            attempt: a.id + '/' + a.generation,
            pair,
            inputs: a.sources,
            order: a.sources.at(-1)?.at ?? 0,
            status: a.status,
          }));
        setJobs(tasks.filter((j) => j.status === 'working'));
        setFailed(tasks.filter((j) => j.status !== 'working'));
        const at = next.paths.find((p) => p.id === next.active)?.cursor;
        return at && readingVersion(next, at).answer.revision;
      },
      warning: setMessage,
      progress: setDelivery,
      deployment: setDeployment,
      offline: () => {
        setDeployment(undefined);
        setOnline(false);
      },
    });
  }
  const retryPairing = useRef<(() => void) | undefined>(undefined);
  const [connecting, setConnecting] = useState(false);
  useLifetime(() => {
    let live = true;
    let pending = false;
    let attempts = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    async function restore() {
      if (!live || pending || connection.current) return;
      clearTimeout(timer);
      pending = true;
      if (defaultServer) setConnecting(true);
      try {
        const restored = await run({ kind: 'RestoreReader' });
        if (!live || !restored || connection.current || (!defaultServer && current.current !== empty)) return;
        const { pair, book: previous } = restored;
        connection.current = pair;
        setPaired(true);
        if (previous && current.current === empty) {
          current.current = previous;
          setBook(previous);
        }
        follow(pair);
      } catch {
        Logger.warn('reader.restore_failed');
        if (live && defaultServer) timer = setTimeout(() => void restore(), Math.min(15000, 1000 * 2 ** attempts++));
      } finally {
        pending = false;
        if (live && defaultServer) setConnecting(false);
      }
    }
    retryPairing.current = () => void restore();
    void restore();
    return () => {
      live = false;
      clearTimeout(timer);
      retryPairing.current = undefined;
      unfollow();
      disposers.current.forEach((f) => f());
      controllers.current.forEach((c) => c.abort());
      readerDiscussion.reset();
    };
  });
  function disconnect() {
    const active = connection.current;
    if (!active) return;
    connection.current = undefined;
    unfollow();
    setPaused(active);
    setDeployment(undefined);
    setOnline(false);
    setPaired(false);
    setJobs([]);
    setFailed([]);
    setMessage('');
    setDelivery(undefined);
    controllers.current.forEach((c) => c.abort());
    disposers.current.forEach((f) => f());
    readerDiscussion.reset();
  }

  function reconnect() {
    const saved = paused ?? connection.current;
    if (!saved) return retryPairing.current?.();
    const active = { ...saved };
    connection.current = active;
    setPaused(undefined);
    setPaired(true);
    setMessage('');
    follow(active);
  }

  async function pair(url: string, credential: string, method: PairMethod) {
    try {
      const next = await run({ kind: 'PairReader', host: url, credential, method });
      controllers.current.forEach((c) => c.abort());
      disposers.current.forEach((f) => f());
      readerDiscussion.reset();
      const firstConnection = !connection.current && !paused;
      setPaused(undefined);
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
      setMessage(method === 'password' ? 'Could not pair. Check the address and password.' : 'Could not pair. Check the address and code.');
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
  function placeAnswer(job: Job, task: Inferred, sources: Evidence[], question: string, result: Generated) {
    const { id, origin, prior, order, root } = job;
    const revise = prior && origin && !origin.fork && !origin.at.option && task.kind === 'context';
    const turnId = root ?? (revise ? prior.id : id);
    const turn = {
      ...blank(turnId, order, sources),
      attempt: task.attempt,
      problemTitle: task.problemTitle || prior?.problemTitle,
      title: result.title,
      question,
      code: result.code,
      explanation: result.explanation,
      focusSteps: origin ? result.focusSteps : undefined,
      revision: id,
    };
    if (root || revise) change(amend(current.current, turn));
    else if (origin) change(append(current.current, origin, turn));
    return turnId;
  }
  async function answerJob(job: Job, signal: AbortSignal) {
    const { id, origin, prior, inputs, pair: auth, order, root } = job;
    const sources = orderedSources(prior?.sources ?? [], inputs);
    const task = await run({ kind: 'InferTask', pair: auth, prior, sources, signal });
    if (signal.aborted) return;
    const question = questionOf(task);
    if (root && current.current.turns[root]?.order === order)
      change(update(current.current, root, { question, problemTitle: task.problemTitle, attempt: task.attempt }));
    const optimized = !!origin?.at.option;
    const prompt = promptOf(task, question);
    const generateOne = (level: number) =>
      run({
        kind: 'GenerateAnswer',
        pair: auth,
        prior,
        question: prompt,
        level,
        signal,
        strategy: optimized ? 'Retain the selected optimized algorithm' : task.strategies[level],
      });
    const alternates = task.alternates ?? [];
    const base = generateOne(0);
    const extra = Promise.allSettled((optimized ? [] : improvementLevels(task)).map(generateOne));
    const otherReadings = Promise.allSettled(alternates.map((q) => run({ kind: 'GenerateAnswer', pair: auth, prior, question: q, level: 0, signal })));
    const result = await base;
    if (signal.aborted) return;
    const turnId = placeAnswer(job, task, sources, question, result);
    const alternatives = distinctApproaches(result, await extra);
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
          { ...fork, ...reply.value, question: alternates[i] }
        )
      );
    }
  }
  async function work(job: Job) {
    const { id, order, root } = job;
    if (controllers.current.has(id)) return;
    const control = new AbortController();
    const { signal } = control;
    controllers.current.set(id, control);
    setJobs((list) => [...list, job]);
    setFailed((list) => list.filter((j) => j.id !== id));
    setMessage('');
    try {
      await answerJob(job, signal);
    } catch {
      if (!signal.aborted && (!root || current.current.turns[root]?.order === order)) {
        control.abort();
        Logger.warn('reader.generation_failed');
        setFailed((list) => [...list, { ...job, attempt: id + '/' + serial() }]);
      }
    } finally {
      controllers.current.delete(id);
      setJobs((list) => list.filter((j) => j.id !== id));
    }
  }
  function answersHere({ origin }: Job) {
    return (
      !origin?.fork &&
      origin?.path === path?.id &&
      origin?.at.turn === cursor?.turn &&
      origin?.at.option === cursor?.option
    );
  }
  function sendCapture(to: ProblemFeed, { id, order, prior, fresh, mode, pseudo }: Capture) {
    const example = prior?.sources[0]?.kind === 'example' ? prior : undefined;
    const context: Evidence[] = example
      ? [{ id: 'example-' + order, kind: 'chat', at: order - 1, text: contextText(example) }]
      : [];
    const capture: Submission = {
      id,
      parent: example ? undefined : ((prior && selected)?.id ?? prior?.revision),
      pseudo,
      mode: !prior || example ? 'new' : mode,
      sources: [...context, ...fresh],
    };
    void run({ kind: 'SubmitCapture', feed: to, capture }).catch((error) => {
      Logger.withError(error).warn('reader.capture_failed');
      setDelivery(undefined);
      setMessage('Could not save this capture.');
    });
  }
  function submit(inputs: Evidence[], mode: 'new' | 'fork' | 'continue', pseudo = false) {
    const auth = connection.current;
    if (!auth || !inputs.length) return false;
    const prior = mode === 'new' ? undefined : answer;
    const inFlight =
      mode === 'continue'
        ? jobs.filter(answersHere).flatMap((j) => j.inputs.filter((s) => s.kind === 'image'))
        : [];
    const fresh = newEvidence(inputs, orderedSources(prior?.sources ?? [], inFlight));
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
      sendCapture(feed.current, { id, order, prior, fresh, mode, pseudo });
      return true;
    }
    void work({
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
      const value = (await run({ kind: 'ReadClipboard', target: kind, pasted })).trim();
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
      const inputs = await run({ kind: 'CollectSources', scope: auth.scope, from: source });
      if (!inputs.length || connection.current !== auth) return false;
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
    deployment,
    server: connection.current?.url ?? paused?.url,
    defaultServer,
    connecting,
    online,
    disconnect,
    reconnect,
    text,
    paste,
    pick,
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
      if (feed.current) run({ kind: 'RetryDelivery', feed: feed.current });
    },
    showMessage: setMessage,
    dismissMessage: () => setMessage(''),
    failed: failed.filter(relevant),
    jobs: jobs.filter(relevant),
    canCancel: !followsProblems,
    retry: (job: Job) => (feed.current ? run({ kind: 'RetryAnswer', feed: feed.current, id: job.id }) : work(job)),
    cancel,
  };
}
