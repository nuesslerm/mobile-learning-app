import { describe, expect, it } from 'vitest';

import { quickReplies } from '../quickReplies';
import type { T3Snapshot } from '../t3Mobile';

const answered = (text: string, extra: Partial<T3Snapshot> = {}): T3Snapshot => ({
  thread: { id: 'thread', title: 'Thread' } as T3Snapshot['thread'],
  messages: [
    { id: 'question', role: 'user', text: 'Review the changed files.' },
    { id: 'answer', role: 'assistant', text },
  ],
  ...extra,
});

describe('quickReplies', () => {
  it('given a finished answer offering a change, when read, then both one-tap answers are offered', () => {
    expect(quickReplies(answered('I can store the range first.\nShall I make the change?'))).toEqual(['Make the change', 'Show the diff']);
  });

  it('given an answer asking something else, when read, then nothing is offered', () => {
    expect(quickReplies(answered('Which file should I open?'))).toEqual([]);
  });

  it('given a run still going, when the text already offers a change, then nothing is offered yet', () => {
    expect(quickReplies(answered('Shall I fix it?', { runs: [{ id: 'run', status: 'running' }] }))).toEqual([]);
  });

  it('given the person has answered, when read, then the offer is gone', () => {
    const snapshot = answered('Shall I fix it?');
    snapshot.messages.push({ id: 'reply', role: 'user', text: 'Show the diff' });
    expect(quickReplies(snapshot)).toEqual([]);
  });
});
