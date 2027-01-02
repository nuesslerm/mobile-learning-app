import { bindUseCases } from '@lib/use-case';
import { traceUseCases } from '@lib/use-case/testing';
import { expect, it, vi } from 'vitest';

import { empty } from '../../domain/journal';
import type { ReaderPorts } from '../../domain/ports';
import type { Preferences } from '../../domain/preferences';
import type { ProblemFeed } from '../../domain/problems';
import { readerHandlers } from '../useCases';

const pair = { url: 'https://fixture.invalid', token: 'fixture', scope: 'test' };
const recording = { stop: async () => ({ uri: 'clip', mime: 'audio/mp4' }), cancel: async () => undefined };
const feed: ProblemFeed = { close: vi.fn(), select: vi.fn(), retry: vi.fn(), submit: vi.fn(async () => undefined) };
const ports = {
  restore: async () => pair,
  saved: async () => empty,
  save: vi.fn(),
  connect: async () => pair,
  infer: async () => ({ kind: 'followup' }),
  generate: async () => { throw new Error('offline'); },
  openProblems: () => feed,
  clipboard: async () => 'text',
  copyText: async () => true,
  photos: async () => [],
  pasteSource: async () => [{ id: 'copied', kind: 'chat', at: 1, text: 'Copied' }],
  record: async () => recording,
  preferences: { load: async () => undefined, save: async () => undefined },
} as unknown as ReaderPorts;

it('Given bound use cases, When each is run, Then each is in the trace under its own name', async () => {
  // Given the use cases of the reader
  const trace = traceUseCases();
  const run = bindUseCases(readerHandlers, ports);
  const { signal } = new AbortController();

  // When each is run, and no answer can be generated
  expect(await run({ kind: 'RestoreReader' })).toEqual({ pair, book: empty });
  await run({ kind: 'PairReader', host: pair.url, credential: '1', method: 'code' });
  run({ kind: 'SaveJournal', pair, book: empty });
  await run({ kind: 'InferTask', pair, sources: [], signal });
  await run({ kind: 'GenerateAnswer', pair, question: 'Why?', level: 0, signal }).catch(() => undefined);
  const followed = run({ kind: 'FollowProblems', pair, receive: () => undefined, warning: () => undefined, progress: () => undefined });
  expect(followed).toBe(feed);
  await run({ kind: 'SubmitCapture', feed, capture: { id: 'a', mode: 'new', sources: [] } });
  run({ kind: 'SelectAnswer', feed, id: 'a' });
  run({ kind: 'RetryAnswer', feed, id: 'a' });
  run({ kind: 'RetryDelivery', feed });
  run({ kind: 'UnfollowProblems', feed });
  expect(await run({ kind: 'CopyText', text: 'ab1234567' })).toBe(true);
  await run({ kind: 'ReadClipboard', target: 'text' });
  expect(await run({ kind: 'CollectSources', scope: 'test', from: 'camera' })).toEqual([]);
  expect(await run({ kind: 'CollectSources', scope: 'test', from: 'clipboard' })).toMatchObject([{ id: 'copied' }]);
  await run({ kind: 'StartRecording' });
  await run({ kind: 'FinishRecording', recording });
  await run({ kind: 'CancelRecording', recording });
  await run({ kind: 'LoadPreferences' });
  await run({ kind: 'SavePreferences', value: {} as Preferences });

  // Then the trace names every handler, and only the failed one as an error
  const answered = trace.answered();
  expect(Object.keys(answered)).toEqual(Object.keys(readerHandlers).sort());
  expect(Object.entries(answered).filter(([, outcomes]) => outcomes.includes('error'))).toEqual([['GenerateAnswer', ['error']]]);
  expect([feed.submit, feed.select, feed.retry, feed.close].map((call) => vi.mocked(call).mock.calls.length)).toEqual([1, 1, 1, 1]);
});
