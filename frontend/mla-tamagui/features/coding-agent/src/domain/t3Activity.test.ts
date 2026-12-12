import { describe, expect, it } from 'vitest';

import { t3NeedsYou, t3Working } from './t3Activity';

const snap = (messages: unknown[], turnItems: unknown[] = []) => ({ thread: { id: 't', projectId: 'p', title: 'New thread' }, messages, turnItems }) as never;

describe('t3Working', () => {
  it('Given a tool still running, when asked, then the chat is mid-turn', () => {
    expect(t3Working(snap([{ id: 'm', role: 'user', runId: 'r', text: 'go' }], [{ id: 'i', type: 'command_execution', runId: 'r', status: 'inProgress' }]))).toBe(true);
  });

  it('Given the reader spoke last and no reply came, when asked, then the chat is mid-turn', () => {
    expect(t3Working(snap([{ id: 'm', role: 'user', runId: 'r', text: 'go' }]))).toBe(true);
  });

  it('Given the reply landed and nothing runs, when asked, then the chat is idle', () => {
    expect(t3Working(snap(
      [{ id: 'm', role: 'user', runId: 'r', text: 'go' }, { id: 'a', role: 'assistant', runId: 'r', text: 'done' }],
      [{ id: 'i', type: 'assistant_message', runId: 'r', messageId: 'a', status: 'completed' }],
    ))).toBe(false);
  });
});

describe('t3NeedsYou', () => {
  const user = { id: 'm', role: 'user', runId: 'r', text: 'go' };

  it('Given an approval request that waits, when asked, then the chat needs the reader', () => {
    expect(t3NeedsYou(snap([user], [{ id: 'q', type: 'approval_request', runId: 'r', status: 'waiting' }]))).toBe(true);
  });

  it('Given a question that waits, when asked, then the chat needs the reader', () => {
    expect(t3NeedsYou(snap([user], [{ id: 'q', type: 'user_input_request', runId: 'r', status: 'waiting' }]))).toBe(true);
  });

  it('Given an approval that was answered, when asked, then the chat no longer needs the reader', () => {
    expect(t3NeedsYou(snap([user], [{ id: 'q', type: 'approval_request', runId: 'r', status: 'completed' }]))).toBe(false);
  });

  it('Given the latest run ended in an error, when asked, then the chat needs the reader', () => {
    expect(t3NeedsYou(snap([user], [{ id: 'e', type: 'error', runId: 'r', status: 'completed' }]))).toBe(true);
  });

  it('Given an error from an earlier run and a newer message, when asked, then the chat is not stuck', () => {
    expect(t3NeedsYou(snap([user, { id: 'm2', role: 'user', runId: 'r2', text: 'again' }], [{ id: 'e', type: 'error', runId: 'r', status: 'completed' }]))).toBe(false);
  });
});
