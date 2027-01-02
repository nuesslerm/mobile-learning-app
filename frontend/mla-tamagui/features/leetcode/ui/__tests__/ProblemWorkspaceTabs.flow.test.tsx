import {
  createFakeAudioRecorder,
  createFakeVoiceEditTransport,
  screen,
  setStackHeadersRendered,
  userEvent,
  waitFor,
  type FlowSession,
} from '@lib/flow-test-harness';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { useCodeHistoryStore } from '../../state/codeHistoryStore';
import { app } from '../../../../tests/flow/app';
import type {
  LeetCodeGatewayPort,
  LeetCodePortOverrides,
  RunResponse,
  VoiceEditTransportPort,
} from '../..';

// The Problem and History tabs beside the code: read the problem or bring a saved version back without leaving the editor.

const ACCEPTED: RunResponse = {
  source: 'backend-run',
  kind: 'test',
  state: 'SUCCESS',
  requestId: 'flow-request',
  run_success: true,
  status_msg: 'Accepted',
  total_correct: 5,
  total_testcases: 5,
};

const gateway: LeetCodeGatewayPort = {
  userStatus: vi.fn(async () => ({ isSignedIn: true, username: 'flow-user' })),
  test: vi.fn(async () => ({ ...ACCEPTED, interpret_id: 'flow-interpret' })),
  submit: vi.fn(async () => ACCEPTED),
  poll: vi.fn(async () => ACCEPTED),
  runLocal: vi.fn(async () => ACCEPTED),
  format: vi.fn(async (p: { lang: string; code: string }) => `# formatted\n${p.code}`),
  loginCaptureStatus: vi.fn(async () => ({ active: false, expiresAt: null })),
};

async function openEditor(): Promise<FlowSession> {
  setStackHeadersRendered(true);
  const ports: LeetCodePortOverrides = {
    gateway,
    voice: createFakeVoiceEditTransport() as unknown as VoiceEditTransportPort,
    audio: createFakeAudioRecorder(),
  };
  const session = await app.render('/leetcode/two-sum', { overrides: { leetcode: ports } });
  await session.editor();
  return session;
}

beforeEach(() => useCodeHistoryStore.setState({ snapshots: [] }));

describe('the problem workspace tabs', () => {
  it('given the editor, when Problem is tapped, then the statement shows and Code brings the editor back', async () => {
    await openEditor();

    await userEvent.click(screen.getByTestId('ProblemWorkspaceTab-problem'));
    await waitFor(() => expect(screen.getByTestId('ProblemWorkspaceDescription').textContent).toContain('target'));
    await userEvent.click(screen.getByTestId('ProblemWorkspaceTab-code'));

    expect(screen.queryByTestId('ProblemWorkspaceDescription')).toBeNull();
  });

  it('given a saved version, when it is restored from History, then the editor holds it and Code is showing', async () => {
    useCodeHistoryStore.getState().record({ problemId: 'two-sum', language: 'python3', code: 'print("saved")', reason: 'run' });
    const session = await openEditor();

    await userEvent.click(screen.getByTestId('ProblemWorkspaceTab-history'));
    await userEvent.click(screen.getByTestId('CodeHistoryRestore'));

    const editor = await session.editor();
    await waitFor(() => expect(editor.text()).toBe('print("saved")'));
    expect(screen.queryByTestId('ProblemWorkspaceHistory')).toBeNull();
  });
});
