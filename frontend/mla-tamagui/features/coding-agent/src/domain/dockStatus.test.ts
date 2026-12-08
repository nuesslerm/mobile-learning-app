import { describe, expect, it } from 'vitest';

import { deriveDockStatus, withWorkingChats } from './dockStatus';

const thread = (over: Record<string, unknown>) =>
  ({ title: 'Fix login', latestTurn: null, session: null, archivedAt: null, deletedAt: null, ...over }) as never;

describe('deriveDockStatus', () => {
  it('Given no threads, when deriving, then the pill is idle', () => {
    expect(deriveDockStatus([])).toEqual({ kind: 'idle' });
  });

  it('Given two running threads, when deriving, then it is working with the count and the first title', () => {
    const status = deriveDockStatus([
      thread({ title: 'A', session: { status: 'running' } }),
      thread({ title: 'B', latestTurn: { state: 'running' } }),
    ]);
    expect(status).toEqual({ kind: 'working', count: 2, title: 'A' });
  });

  it('Given a failed thread beside a running one, when deriving, then it needs you', () => {
    const status = deriveDockStatus([
      thread({ title: 'Run', session: { status: 'running' } }),
      thread({ title: 'Broke', session: { status: 'error' } }),
    ]);
    expect(status).toEqual({ kind: 'needs-you', title: 'Broke' });
  });

  it('Given an archived running thread, when deriving, then it is ignored', () => {
    expect(deriveDockStatus([thread({ session: { status: 'running' }, archivedAt: '2026-01-01' })])).toEqual({ kind: 'idle' });
  });
});

describe('withWorkingChats', () => {
  it('Given an idle pill and a desktop chat mid-turn, when counted in, then the pill shows it working with the chat title', () => {
    expect(withWorkingChats({ kind: 'idle' }, ['New thread'])).toEqual({ kind: 'working', count: 1, title: 'New thread' });
  });

  it('Given a run that needs you, when a chat is mid-turn, then the pill keeps asking for you', () => {
    expect(withWorkingChats({ kind: 'needs-you', title: 'Fix' }, ['New thread'])).toEqual({ kind: 'needs-you', title: 'Fix' });
  });

  it('Given a working run and a chat mid-turn, when counted in, then the count adds up', () => {
    expect(withWorkingChats({ kind: 'working', count: 1, title: 'A' }, ['B'])).toEqual({ kind: 'working', count: 2, title: 'A' });
  });
});
