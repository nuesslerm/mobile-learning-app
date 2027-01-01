import { expect, it } from 'vitest';

import type { TerminalEvents } from './tabs';
import { createTerminalConnectionStore } from './terminalConnectionStore';

it('given a subscribed terminal that disconnects, when reconnect is called, then a replacement reports output', async () => {
  const receipts: (TerminalEvents & { closed: boolean })[] = [];
  const open = async (events: TerminalEvents) => {
    const receipt = { ...events, closed: false };
    receipts.push(receipt);
    return {
      write() {},
      resize() {},
      close() { receipt.closed = true; },
    };
  };
  const store = createTerminalConnectionStore(
    open,
    () => ({ cols: 80, rows: 24 }),
    { output: '', snapshot: 0 },
  );
  const unsubscribe = store.subscribe(() => {});
  await Promise.resolve();
  receipts[0].onError('Terminal disconnected');
  expect(store.snapshot().error).toBe('Terminal disconnected');

  store.reconnect();
  await Promise.resolve();
  receipts[0].onOutput('stale output', true);
  receipts[1].onOutput('replacement output', true);

  expect(receipts[0].closed).toBe(true);
  expect(receipts[1].closed).toBe(false);
  expect(store.snapshot()).toMatchObject({ error: '', ready: true, output: 'replacement output' });
  unsubscribe();
});
