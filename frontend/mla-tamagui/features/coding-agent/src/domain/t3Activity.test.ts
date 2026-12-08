import { describe, expect, it } from 'vitest';

import { t3Working } from './t3Activity';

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
