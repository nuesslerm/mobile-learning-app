import { bindUseCases } from '@lib/use-case';
import { traceUseCases } from '@lib/use-case/testing';
import { CommandId, ThreadId } from '@app/remote-chat-agent-contracts/orchestration';
import { expect, it, vi } from 'vitest';

import { createFixtureDispatchRunsGateway, FIXTURE_DISPATCH_RUN_IDS } from '../../testing';
import { createFixturePorts } from '../../testing/fixturePorts';
import { codingAgentHandlers } from '../useCases';
import { FakeGateway } from './fakeGateway';

const chatText = { size: 14, font: 'mono', lineSpacing: 'compact' } as const;
const signal = new AbortController().signal;

it('Given bound use cases, When each is run, Then each is in the trace under its own name', async () => {
  // Given the use cases of the coding agent on ports in memory, and an update channel that is down
  const trace = traceUseCases();
  const share = vi.fn(async () => undefined);
  const gateway = new FakeGateway();
  const run = bindUseCases(codingAgentHandlers, {
    ...createFixturePorts(),
    imageActionsFor: () => ({ share }),
    pastePairingLink: async () => 'orca://pair',
    dispatchRuns: createFixtureDispatchRunsGateway(),
    appUpdate: { checkNow: async () => ({ status: 'available', updateId: 'u1' }), install: async () => { throw new Error('offline'); } },
  });

  // When each is run
  await run({ kind: 'SaveChatText', chatText });
  expect(await run({ kind: 'LoadChatText' })).toEqual(chatText);
  await run({ kind: 'SaveAppearance', appearance: 'light' });
  expect(await run({ kind: 'LoadAppearance' })).toBe('light');
  await run({ kind: 'SaveNotifications', enabled: true });
  expect(await run({ kind: 'LoadNotifications' })).toBe(true);
  await run({ kind: 'SaveLastUpdateCheck', at: 7 });
  expect(await run({ kind: 'LoadLastUpdateCheck' })).toBe(7);
  await run({ kind: 'SaveToken', token: 'given' });
  expect(await run({ kind: 'LoadToken' })).toBe('given');
  expect(await run({ kind: 'LoadAppInfo' })).toEqual({ version: '1.0.0', build: '1' });
  expect(await run({ kind: 'CheckForUpdate' })).toMatchObject({ updateId: 'u1' });
  await run({ kind: 'InstallUpdate', updateId: 'u1' }).catch(() => undefined);
  await run({ kind: 'OpenLink', url: 'https://example.com' });
  expect(await run({ kind: 'CopyMessage', text: 'hi' })).toBe(true);
  const actions = await run({ kind: 'LoadImageActions', image: { uri: 'a.png', name: 'a', mimeType: 'image/png' }, signal });
  await run({ kind: 'ActOnImage', actions, action: 'share' });
  expect(share).toHaveBeenCalledTimes(1);
  expect(await run({ kind: 'LoadCameraPermission' })).toMatchObject({ granted: false });
  expect(await run({ kind: 'AskForCamera' })).toMatchObject({ granted: true });
  expect(await run({ kind: 'PastePairingLink' })).toBe('orca://pair');
  expect(await run({ kind: 'ListDispatchRuns' })).not.toHaveLength(0);
  expect(await run({ kind: 'LoadDispatchRun', runId: FIXTURE_DISPATCH_RUN_IDS.running })).toMatchObject({ status: 'running' });
  expect(await run({ kind: 'ProbeServer', gateway })).toMatchObject({ selectedCli: 'opencode' });
  await run({ kind: 'SendThreadCommand', gateway, command: { type: 'thread.session.stop', commandId: CommandId.parse('c1'), threadId: ThreadId.parse('t1'), createdAt: '2026-12-31T00:00:00.000Z' } });
  expect(gateway.dispatched).toHaveLength(1);

  // Then the trace names every handler, and only the failed one as an error
  const answered = trace.answered();
  expect(Object.keys(answered)).toEqual(Object.keys(codingAgentHandlers).sort());
  expect(Object.entries(answered).filter(([, outcomes]) => outcomes.includes('error'))).toEqual([['InstallUpdate', ['error']]]);
});

it('Given a stored token, When an empty one is saved, Then no token is left', async () => {
  // Given a stored token
  const run = bindUseCases(codingAgentHandlers, createFixturePorts());
  await run({ kind: 'SaveToken', token: 'given' });

  // When an empty one is saved
  await run({ kind: 'SaveToken', token: '' });

  // Then none is stored
  expect(await run({ kind: 'LoadToken' })).toBeNull();
});
