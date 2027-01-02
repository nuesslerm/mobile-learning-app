/// <reference types="vite/client" />
import type { OpenProblems } from '../../domain/ports';
import { act, createFlowApp, screen, waitFor } from '@lib/flow-test-harness';
import type { ComponentType } from 'react';
import { expect, it } from 'vitest';
import { applyEvent, type RemoteAnswer, type Snapshot } from '../../domain/problems';

const app = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../reader-app/**/*.tsx'),
  routesRoot: '../../../../reader-app/',
  includeRootLayout: true,
});

it('Given an empty cache, When RCA pauses mid-sentence and mid-function, Then the reader shows each prefix before completion and keeps the selected question', async () => {
  const first: RemoteAnswer = {
    id: 'initial',
    thread: 'thread',
    problem: 'sum',
    question: 'first',
    previous: null,
    parent: null,
    level: 0,
    status: 'working',
    generation: 1,
    read: true,
    archived: false,
    sources: [{ id: 'image', at: 1, kind: 'image', text: 'Task' }],
    text: '## Question\nFind two',
  };
  let send: (state: Snapshot) => void = () => {
    throw new Error('No subscription');
  };
  const openProblems: OpenProblems = (_pair, receive) => {
    send = receive;
    receive({ seq: 1, selected: 'initial', answers: [first] });
    return {
      close() {},
      select() {},
      retry() {},
      submit: async () => undefined,
    };
  };
  const reader = {
    restore: async () => ({
      url: 'https://fixture.invalid',
      token: 'fixture',
      scope: 'test',
    }),
    saved: async () => undefined,
    save: () => undefined,
    openProblems,
  };
  await app.render('/reader', { overrides: { reader } });
  await screen.findByText('Find two');
  const prefix = {
    ...first,
    text: first.text + ' numbers.\n## Answer\nScan each\n## Code\n~~~python\ndef pair(nums):\n  for i in',
  };
  act(() => send({ seq: 2, selected: 'initial', answers: [prefix] }));
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Scan each');
  expect(screen.getByTestId('ReaderCode').textContent).toContain('for i in');
  const done: RemoteAnswer = {
    ...prefix,
    status: 'complete',
    text: prefix.text + ' nums:\n    yield i\n~~~',
  };
  const reply: RemoteAnswer = {
    ...done,
    id: 'reply',
    parent: done.id,
    question: 'second',
    read: false,
    text: '## Question\nWhy distinct?\n## Answer\nAvoid reuse.',
  };
  act(() => send({ seq: 3, selected: 'initial', answers: [done, reply] }));
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 2');
  expect(screen.getByTestId('ReaderCode').textContent).toContain('yield i');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Find two numbers.');
  const failed: RemoteAnswer = {
    ...done,
    id: 'later',
    previous: done.id,
    parent: done.id,
    status: 'failed',
  };
  const fixed: RemoteAnswer = {
    ...done,
    id: 'fix',
    previous: failed.id,
    parent: failed.id,
    status: 'complete',
  };
  act(() => send({ seq: 4, selected: failed.id, answers: [done, reply, failed] }));
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('Could not finish');
  const incomplete = { ...fixed, base_complete: true, missing: ['Example'] };
  act(() => send({ seq: 5, selected: fixed.id, answers: [done, reply, failed, incomplete] }));
  expect(screen.getByTestId('ReaderCode').textContent).toContain('yield i');
  expect(screen.getByTestId('ReaderRetry').textContent).toContain('Retry');
  const preserved: RemoteAnswer = {
    ...fixed,
    status: 'failed',
    base_complete: true,
    missing: [],
    text: '## Question\nAssign a shift\n## Answer\nA roster owns shifts.\n## Code\n~~~python\nclass Roster: ...\n~~~\n## Cost\nDesign trade-off: Fixed shifts.',
  };
  act(() => send({ seq: 6, selected: fixed.id, answers: [done, reply, failed, preserved] }));
  expect(screen.getByTestId('ReaderCode').textContent).toContain('class Roster');
  expect(screen.queryByTestId('ReaderStatus')).toBeNull();
  act(() => send({ seq: 7, selected: fixed.id, answers: [done, reply, failed, fixed] }));
  expect(screen.getByTestId('LandscapeReader').textContent).not.toContain('Could not finish');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 2');
});

it('Given RCA Word Ladder II answers, When reading the example and its optimization before the count, Then the reader marks each question exactly once', async () => {
  function answer(
    id: string,
    question: string,
    parent: string | null,
    base?: string,
    level = 0
  ): RemoteAnswer {
    return {
      id,
      thread: base ? id : 'original',
      question: base ?? id,
      problem: 'ladder',
      parent,
      previous: null,
      base,
      level,
      generation: 1,
      read: parent === null,
      status: 'complete',
      archived: false,
      text: '## Question\n' + question + '\n## Answer\n' + id + '\n## Code\n~~~python\nreturn paths\n~~~',
      sources: [
        {
          id,
          kind: 'chat',
          at: parent === null ? 1 : parent === 'root' ? 2 : 3,
          text: question,
        },
      ],
    };
  }
  let state: Snapshot = {
    selected: 'root',
    seq: 1,
    answers: [
      answer('root', 'Word Ladder II', null),
      answer('parents', 'Word Ladder II', null, 'root', 1),
      answer('edits', 'Word Ladder II', null, 'root', 2),
    ],
  };
  let send: (state: Snapshot) => void = () => {
    throw new Error('No subscription');
  };
  const openProblems: OpenProblems = (_pair, receive) => {
    send = receive;
    receive(state);
    return {
      close() {},
      retry() {},
      submit: async () => undefined,
      select(id) {
        const question = state.answers.find((a) => a.id === id)!.question;
        state = applyEvent(state, {
          type: 'problem.selected',
          id,
          question,
          seq: state.seq + 1,
        });
        receive(state);
      },
    };
  };
  const reader = {
    restore: async () => ({
      url: 'https://fixture.invalid',
      token: 'fixture',
      scope: 'test',
    }),
    saved: async () => undefined,
    save: () => undefined,
    openProblems,
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await screen.findByText('Word Ladder II');
  function verify(position: string, badge: string) {
    expect(screen.getByTestId('LandscapeReader').textContent).toContain(position);
    expect(screen.getByTestId('ReaderHistory').textContent).toBe(badge);
  }
  function arrive(...answers: RemoteAnswer[]) {
    for (const answer of answers)
      state = applyEvent(state, {
        type: 'problem.answer',
        seq: state.seq + 1,
        answer,
      });
    act(() => send(state));
  }
  verify('1 / 1', '');
  arrive(answer('count', 'How many shortest ladders?', 'root'));
  verify('1 / 2', '1');
  arrive(
    answer('example', 'Show one shortest ladder', 'count'),
    answer('single', 'Show one shortest ladder', 'count', 'example', 1)
  );
  verify('1 / 3', '2');
  await session.tap('ReaderHistory');
  await session.tap('ReaderEntry-example-base');
  verify('3 / 3', '1');
  await session.tap('ReaderHistory');
  await session.tap('ReaderApproach-single');
  verify('3 / 3', '1');
  expect(state.selected).toBe('single');
  await session.tap('ReaderPrevious');
  verify('2 / 3', '');
  expect(state.selected).toBe('count');
  expect(state.answers.every((a) => a.read)).toBe(true);
});

it('Given an answer I have opened, When a correction finishes, Then I can keep reading and open the update when ready', async () => {
  const base: RemoteAnswer = {
    id: 'base',
    thread: 'thread',
    question: 'q',
    problem: 'sum',
    previous: null,
    parent: null,
    level: 0,
    read: true,
    archived: false,
    status: 'complete',
    generation: 1,
    sources: [{ id: 'one', at: 1, kind: 'image', text: 'Input' }],
    text: '## Question\nFind one pair\n## Answer\nStop at a match.\n## Code\n~~~python\nreturn first\n~~~',
  };
  const revised: RemoteAnswer = {
    ...base,
    id: 'corrected',
    parent: base.id,
    previous: base.id,
    sources: [
      ...base.sources,
      {
        id: 'two',
        at: 2,
        kind: 'image',
        text: 'Correction',
        desktop: {
          requested: 'hybrid',
          sequence: 2,
          ax: {
            scope: 'document',
            blocks: [
              { role: 'AXStaticText', text: 'Login' },
              { role: 'AXStaticText', text: '\u{f042}' },
              { role: 'AXHeading', text: 'Return every pair' },
              { role: 'AXStaticText', text: 'Return every pair' },
              { role: 'AXStaticText', text: 'Distinct indices only' },
            ],
          },
        },
      },
    ],
    text: '## Question\n- Find every pair\n- Distinct indices\n\nFind all matching pairs in the list.\n## Answer\nCollect the matches.\n## Code\n~~~python\nreturn matches\n~~~\n## Example\n~~~mermaid\ngraph LR\nA[Start] --> B[Match]\n~~~',
  };
  const selected: string[] = [];
  let send: (s: Snapshot) => void = () => {
    throw new Error('No subscription');
  };
  const openProblems: OpenProblems = (_pair, receive) => {
    send = receive;
    receive({ seq: 1, selected: base.id, answers: [base] });
    return {
      close() {},
      select(id) {
        selected.push(id);
      },
      retry() {},
      submit: async () => undefined,
    };
  };
  const reader = {
    restore: async () => ({
      url: 'https://fixture.invalid',
      token: 'fixture',
      scope: 'revision',
    }),
    saved: async () => undefined,
    save: () => undefined,
    openProblems,
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await screen.findByText('Find one pair');
  await session.tap('ReaderToggle');
  act(() => send({ seq: 2, selected: revised.id, answers: [base, revised] }));
  expect(screen.getByTestId(`ReaderRevision-${base.id}`)).toBeTruthy();
  expect(screen.getByTestId('ReaderCode').textContent).toContain('return first');
  expect(screen.getByTestId('ReaderStatus').textContent).toContain('View update');
  await session.tap('ReaderStatus');
  expect(screen.getByTestId(`ReaderRevision-${revised.id}`)).toBeTruthy();
  expect(screen.getByTestId('ReaderCode').textContent).toContain('return matches');
  expect(screen.queryByTestId('ReaderStatus')).toBeNull();
  expect(selected.at(-1)).toBe(revised.id);
  await session.tap('ReaderToggle');
  expect(screen.getByTestId('ReaderQuestion').textContent).toContain('Distinct indices');
  expect(screen.getByTestId('ReaderExplanation').textContent).not.toContain('Find all matching');
  expect(screen.getByTestId('ReaderDiagram').textContent).toContain('Match');
  await session.tap('ReaderOpenDiagram');
  expect(screen.getByTestId('ReaderFullExplanation').textContent).toContain('Match');
  await session.tap('ReaderCloseExplanation');
  await session.tap('ReaderSources');
  const sources = () => screen.getByTestId('ReaderSourceList').textContent;
  await session.tap('ReaderFullProblem');
  expect(sources()).toContain('Find all matching pairs in the list.');
  expect(sources()).toContain('2 captures');
  expect(sources()).toContain('Image and accessibility text');
  expect(sources().match(/Return every pair/g)).toHaveLength(1);
  expect(sources()).not.toMatch(/Login|\u{f042}|Distinct indices only/u);
  await session.tap('ReaderOriginal-two');
  expect(sources()).toContain('Distinct indices only');
  expect(sources()).toContain('Login');
  await session.tap('ReaderOriginal-two');
  expect(sources()).not.toContain('Login');
  await session.tap('ReaderCloseHistory');
  await session.tap('ReaderToggle');
});

it('Given an open demo, When pairing with an empty server, Then the answer stays visible and a question sends its code without a local parent', async () => {
  const submitted: Parameters<ReturnType<OpenProblems>['submit']>[0][] = [];
  const openProblems: OpenProblems = (_pair, receive) => {
    receive({ seq: 1, selected: null, answers: [] });
    return {
      close() {},
      select() {},
      retry() {},
      async submit(input) {
        submitted.push(input);
      },
    };
  };
  const clipboard = ['https://fixture.invalid', 'test-invite', 'Why is this shortest?'];
  const reader = {
    restore: async () => undefined,
    connect: async () => ({ url: 'https://fixture.invalid', token: 'fixture', scope: 'test' }),
    save: () => undefined,
    clipboard: async () => clipboard.shift(),
    openProblems,
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await session.tap('ReaderStart');
  await session.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  await session.tap('ReaderSources');
  await session.tap('ReaderContinue');
  await session.tap('ReaderPair');
  await session.tap('ReaderAddress');
  await session.tap('ReaderInvite');
  await session.tap('ReaderConnect');
  await screen.findByTestId('ReaderPick');
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('def find');
  await session.tap('ReaderPaste');
  await waitFor(() => expect(submitted).toHaveLength(1));
  expect(submitted[0].parent).toBeUndefined();
  expect(submitted[0].sources[0].text).toContain('def find');
  expect(submitted[0].sources[1].text).toBe('Why is this shortest?');
});

it('Given one invitation, when disconnecting and reconnecting, then Reader reuses the saved pairing and waits for a new snapshot', async () => {
  const copies: string[] = [];
  let opened = 0;
  let closed = 0;
  let invitations = 0;
  const openProblems: OpenProblems = (pair, receive, _warning, _progress, _offline, deployment) => {
    deployment?.({
      version: 'ab1234567', model: 'claude-sonnet-5-5', effort: 'medium', provider: 'Claude Code',
      fallback: null, answerMode: 'combined', deadlineSeconds: 30,
    });
    expect(pair.token).toBe('stored');
    opened++;
    receive({ seq: opened, selected: null, answers: [] });
    return { close: () => { closed++; }, select() {}, retry() {}, submit: async () => undefined };
  };
  const reader = {
    copyText: async (text: string) => {
      copies.push(text);
      return copies.length !== 2;
    },
    restore: async () => undefined,
    clipboard: async () => 'https://reader.invalid\none-use',
    connect: async (url: string, code: string) => {
      expect(url).toBe('https://reader.invalid');
      expect(code).toBe('one-use');
      invitations++;
      return { url, token: 'stored', scope: 'device' };
    },
    save: () => undefined,
    openProblems,
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await session.tap('ReaderOpenPair');
  await session.tap('ReaderAddress');
  await screen.findByTestId('ReaderConnect');
  expect(screen.getByTestId('ReaderCapture').textContent).not.toContain('one-use');
  await session.tap('ReaderConnect');
  await screen.findByTestId('ReaderPick');
  await session.tap('ReaderCaptureBack');
  await session.tap('ReaderOpenPair');
  expect(screen.getByTestId('ReaderServer').textContent).toContain('Connected');
  expect(screen.getByTestId('ReaderVersion').textContent).toContain('ab1234567 · Claude Sonnet 5.5 · medium');
  await session.tap('ReaderModelInfo');
  const details = (await screen.findByTestId('ReaderModelSetup-Content')).textContent;
  for (const text of ['claude-sonnet-5-5', 'medium', 'Claude Code', '30 seconds', 'None', 'one response']) {
    expect(details).toContain(text);
  }
  await session.tap('ReaderCopyBuild');
  expect((await screen.findByTestId('ReaderCopyStatus')).textContent).toBe('Copied');
  await session.tap('ReaderCopyModel');
  expect((await screen.findByTestId('ReaderCopyStatus')).textContent).toBe('Copy failed');
  await session.tap('ReaderCopyModel');
  expect((await screen.findByTestId('ReaderCopyStatus')).textContent).toBe('Copied');
  expect(copies).toEqual(['ab1234567', 'claude-sonnet-5-5', 'claude-sonnet-5-5']);
  await session.tap('ReaderModelSetup-Close');
  expect(screen.queryByTestId('ReaderModelSetup-Content')).toBeNull();
  expect(screen.queryByTestId('ReaderAddress')).toBeNull();
  await session.tap('ReaderDisconnect');
  expect(closed).toBe(1);
  expect(screen.getByTestId('ReaderServer').textContent).toContain('Disconnected');
  await session.tap('ReaderReconnect');
  expect(screen.getByTestId('ReaderServer').textContent).toContain('Connected');
  expect(opened).toBe(2);
  expect(invitations).toBe(1);
});

it('Given a new phone offline at launch, when the Mac returns, then Reader pairs without input and reconnects with the same token', async () => {
  let attempts = 0;
  let opened = 0;
  const openProblems: OpenProblems = (pair, receive) => {
    expect(pair.token).toBe('stored');
    receive({ seq: ++opened, selected: null, answers: [] });
    return { close() {}, select() {}, retry() {}, submit: async () => undefined };
  };
  const reader = {
    defaultServer: 'https://reader.example.ts.net',
    restore: async () => undefined,
    saved: async () => undefined,
    connect: async (url: string, credential: string, method: string) => {
      expect(url).toBe('https://reader.example.ts.net');
      expect(credential).toBe('');
      expect(method).toBe('tailscale');
      if (++attempts === 1) throw new Error('offline');
      return { url, token: 'stored', scope: 'device' };
    },
    save: () => undefined,
    openProblems,
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await waitFor(() => expect(opened).toBe(1), { timeout: 5000 });
  await session.tap('ReaderOpenPair');
  expect(screen.getByTestId('ReaderServer').textContent).toContain('Connected');
  await session.tap('ReaderDisconnect');
  expect(screen.queryByTestId('ReaderEnterPassword')).toBeNull();
  expect(screen.queryByTestId('ReaderAddress')).toBeNull();
  await session.tap('ReaderReconnect');
  expect(opened).toBe(2);
  expect(attempts).toBe(2);
});


it('Given a public Reader with no stored device, when connecting, then offer a password with the configured host and no identity request', async () => {
  let attempts = 0;
  const reader = {
    defaultServer: 'https://reader.example.org',
    restore: async () => undefined,
    connect: async () => { attempts++; throw new Error('unexpected pairing'); },
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await session.tap('ReaderOpenPair');
  await session.tap('ReaderEnterPassword');
  expect(screen.queryByTestId('ReaderHostInput')).toBeNull();
  expect(screen.getByTestId('ReaderPasswordInput')).toBeTruthy();
  expect(attempts).toBe(0);
});

it('Given a configured public Reader, when launching, pausing and reconnecting, then reuse the saved device without asking for credentials', async () => {
  const url = 'https://reader.example.org';
  const tokens: string[] = [];
  const reader = {
    defaultServer: url,
    restore: async () => ({ url, token: 'stored', scope: 'device' }),
    saved: async () => undefined,
    openProblems: ((pair, receive) => {
      tokens.push(pair.token);
      receive({ seq: tokens.length, selected: null, answers: [] });
      return { close() {}, select() {}, retry() {}, submit: async () => undefined };
    }) satisfies OpenProblems,
  };
  const session = await app.render('/reader', { overrides: { reader } });
  await session.tap('ReaderOpenPair');
  await waitFor(() => expect(screen.getByTestId('ReaderDisconnect')).toBeTruthy());
  function checkStatus(status: string) {
    expect(screen.getByTestId('ReaderServer').textContent).toContain(status + ' · ' + url);
    expect(screen.queryByTestId('ReaderEnterPassword')).toBeNull();
    expect(screen.queryByTestId('ReaderHostInput')).toBeNull();
    expect(screen.queryByTestId('ReaderPasswordInput')).toBeNull();
  }
  checkStatus('Connected');
  await session.tap('ReaderReconnect');
  checkStatus('Connected');
  await session.tap('ReaderDisconnect');
  checkStatus('Disconnected');
  await session.tap('ReaderReconnect');
  checkStatus('Connected');
  expect(tokens).toEqual(['stored', 'stored', 'stored']);
});
