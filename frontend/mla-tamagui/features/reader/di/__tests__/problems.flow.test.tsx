/// <reference types="vite/client" />
import type { OpenProblems } from '../../domain/ports';
import { act, createFlowApp, screen } from '@lib/flow-test-harness';
import type { ComponentType } from 'react';
import { expect, it } from 'vitest';
import type { RemoteAnswer, Snapshot } from '../../domain/problems';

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
    return { close() {}, select() {}, retry() {}, submit: async () => undefined };
  };
  const reader = {
    restore: async () => ({ url: 'https://fixture.invalid', token: 'fixture', scope: 'test' }),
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
  const failed: RemoteAnswer = { ...done, id: 'later', previous: done.id, parent: done.id, status: 'failed' };
  const fixed: RemoteAnswer = {
    ...done,
    id: 'fix',
    previous: failed.id,
    parent: failed.id,
    status: 'complete',
  };
  act(() => send({ seq: 4, selected: failed.id, answers: [done, reply, failed] }));
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('Could not finish');
  act(() => send({ seq: 5, selected: fixed.id, answers: [done, reply, failed, fixed] }));
  expect(screen.getByTestId('LandscapeReader').textContent).not.toContain('Could not finish');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 2');
});
