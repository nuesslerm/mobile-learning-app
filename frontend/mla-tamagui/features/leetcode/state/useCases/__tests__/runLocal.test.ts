import { bindUseCases } from '@lib/use-case';
import { describe, expect, it } from 'vitest';

import type { ErrorCheckpoint } from '../../../domain/editor/errorJump';
import type { CodeRunnerPort, RunCodeParams } from '../../../domain/ports';
import { createFakeCodeRunner, passingRun } from '../../../testing/fakeCodeRunner';
import { runLocalHandler } from '../runs';

const runWith = (runner: CodeRunnerPort) => bindUseCases({ RunLocal: runLocalHandler }, { runner, clock: () => 0 });

const GIVEN: RunCodeParams = { lang: 'python3', code: 'screen text', methodName: 'f', testCases: [] };
const checkpointOf = (text: string): ErrorCheckpoint => ({ text, revision: 1 as never, instance: 'i' });

describe('RunLocal', () => {
  it('Given an editor that answers a checkpoint, When it runs, Then the runner receives the checkpoint text, not the screen text', async () => {
    const runner = createFakeCodeRunner();

    const outcome = await runWith(runner)({ kind: 'RunLocal', editor: { checkpoint: async () => checkpointOf('editor text') }, given: GIVEN, isCurrent: () => true, problemId: 'p', mode: 'tests' });

    expect(runner.calls[0]?.code).toBe('editor text');
    expect(outcome.kind).toBe('answered');
  });

  it('Given no checkpoint in time, When it runs, Then it runs on the screen text', async () => {
    const runner = createFakeCodeRunner();

    await runWith(runner)({ kind: 'RunLocal', editor: { checkpoint: async () => null }, given: GIVEN, isCurrent: () => true, problemId: 'p', mode: 'tests' });

    expect(runner.calls[0]?.code).toBe('screen text');
  });

  it('Given the code moves before the answer, When it lands, Then the outcome is discarded', async () => {
    let current = true;
    const runner: CodeRunnerPort = {
      run: async () => {
        current = false;
        return passingRun();
      },
    };

    const outcome = await runWith(runner)({ kind: 'RunLocal', editor: null, given: GIVEN, isCurrent: () => current, problemId: 'p', mode: 'tests' });

    expect(outcome.kind).toBe('discarded');
  });

  it('Given a screen that has not heard of the last key, When the answer lands, Then the editor decides whether the code moved', async () => {
    const seen: (string | undefined)[] = [];

    const outcome = await runWith(createFakeCodeRunner())({
      kind: 'RunLocal',
      editor: { checkpoint: async () => checkpointOf('editor text') },
      given: GIVEN,
      isCurrent: (params, editorText) => {
        seen.push(editorText);
        return editorText === params.code;
      },
      problemId: 'p',
      mode: 'tests',
    });

    expect(seen).toEqual(['editor text']);
    expect(outcome.kind).toBe('answered');
  });

  it('Given a key typed in the editor during the run, When the answer lands, Then the outcome is discarded', async () => {
    const texts = ['before', 'after'];

    const outcome = await runWith(createFakeCodeRunner())({
      kind: 'RunLocal',
      editor: { checkpoint: async () => checkpointOf(texts.shift() ?? 'after') },
      given: GIVEN,
      isCurrent: (params, editorText) => editorText === params.code,
      problemId: 'p',
      mode: 'tests',
    });

    expect(outcome.kind).toBe('discarded');
  });

  it('Given the runner throws, When it runs, Then the outcome is failed with the error', async () => {
    const boom = new Error('boom');
    const runner: CodeRunnerPort = {
      run: async () => {
        throw boom;
      },
    };

    const outcome = await runWith(runner)({ kind: 'RunLocal', editor: null, given: GIVEN, isCurrent: () => true, problemId: 'p', mode: 'tests' });

    expect(outcome).toMatchObject({ kind: 'failed', error: boom });
  });
});
