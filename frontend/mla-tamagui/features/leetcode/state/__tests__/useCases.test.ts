import { bindUseCases } from '@lib/use-case';
import { traceUseCases } from '@lib/use-case/testing';
import { expect, it, vi } from 'vitest';

import type { LibrarySnapshot } from '../../domain/library/library';
import type { LeetCodePorts } from '../../domain/ports';
import type { ClientEditStat } from '../../domain/voice/editStats';
import { createFakeCodeRunner } from '../../testing/fakeCodeRunner';
import { leetCodeHandlers } from '../useCases';

const library: LibrarySnapshot = { lists: [], lastOpened: 'two-sum' };
const clip = { uri: 'clip', mimeType: 'audio/mp4', durationMs: 10 };
const given = { lang: 'python3', code: 'pass', methodName: 'f', testCases: [] };
const unfollow = vi.fn();
const microphone = { requestPermission: vi.fn(async () => true), start: vi.fn(async () => undefined), stop: vi.fn(async () => clip), subscribe: () => unfollow };
const ports = {
  libraryStorage: { read: async () => library, write: vi.fn(async () => undefined) },
  libraryCover: { pick: async () => 'cover.png' },
  gateway: {
    userStatus: async () => ({ isSignedIn: true, username: 'someone' }),
    loginCaptureStatus: async () => ({ active: false, expiresAt: null }),
    format: async () => { throw new Error('offline'); },
  },
  codeDrafts: { read: async (_: string, language: string) => (language === 'python3' ? 'kept' : null), write: vi.fn(async () => undefined) },
  runner: { ...createFakeCodeRunner(), warmUp: vi.fn() },
  clock: () => 0,
  audio: microphone,
  voice: { transcribe: async () => ({ transcript: 'rename x to y', wallMs: 1 }), plan: async () => ({ transcript: '', alternatives: [], wallMs: 1 }), sendEditStats: vi.fn(async () => undefined) },
} as unknown as LeetCodePorts;

it('Given bound use cases, When each is run, Then each is in the trace under its own name', async () => {
  // Given the use cases of LeetCode
  const trace = traceUseCases();
  const run = bindUseCases(leetCodeHandlers, ports);

  // When each is run, and nothing can be formatted
  expect(await run({ kind: 'LoadLibrary' })).toBe(library);
  await run({ kind: 'SaveLibrary', library });
  expect(await run({ kind: 'PickListCover' })).toBe('cover.png');
  expect(await run({ kind: 'LoadLoginStatus' })).toMatchObject({ isSignedIn: true });
  expect(await run({ kind: 'LoadCaptureStatus' })).toMatchObject({ active: false });
  expect(await run({ kind: 'LoadCodeDrafts', problemId: 'p', languages: ['python3', 'javascript'] })).toEqual({ python3: 'kept', javascript: null });
  await run({ kind: 'SaveCodeDraft', problemId: 'p', language: 'python3', code: 'pass' });
  run({ kind: 'WarmUpRunner', lang: 'python3' });
  expect(await run({ kind: 'RunLocal', editor: null, given, isCurrent: () => true, problemId: 'p', mode: 'run' })).toMatchObject({ kind: 'answered' });
  await run({ kind: 'FormatCode', lang: 'python3', code: 'pass' }).catch(() => undefined);
  expect(run({ kind: 'FollowRecording', listener: () => undefined })).toBe(unfollow);
  expect(await run({ kind: 'StartRecording' })).toBe(true);
  expect(await run({ kind: 'StopRecording' })).toBe(clip);
  await run({ kind: 'CancelRecording' });
  expect(await run({ kind: 'TranscribeClip', clip: { audioUri: clip.uri, mimeType: clip.mimeType, filename: 'a.mp4' } })).toMatchObject({ transcript: 'rename x to y' });
  await run({ kind: 'PlanEdit', instruction: { transcript: 'rename x to y', currentCode: 'x', language: 'python' } });
  await run({ kind: 'ReportEdit', row: {} as ClientEditStat });

  // Then the trace names every handler, and only the failed one as an error
  const answered = trace.answered();
  expect(Object.keys(answered)).toEqual(Object.keys(leetCodeHandlers).sort());
  expect(Object.entries(answered).filter(([, outcomes]) => outcomes.includes('error'))).toEqual([['FormatCode', ['error']]]);
});

it('Given a person who does not allow the microphone, When a recording is started, Then it says so and the microphone stays off', async () => {
  // Given a refusal
  microphone.requestPermission.mockResolvedValueOnce(false);
  microphone.start.mockClear();

  // When a recording is started
  const started = await bindUseCases(leetCodeHandlers, ports)({ kind: 'StartRecording' });

  // Then nothing records
  expect(started).toBe(false);
  expect(microphone.start).not.toHaveBeenCalled();
});
