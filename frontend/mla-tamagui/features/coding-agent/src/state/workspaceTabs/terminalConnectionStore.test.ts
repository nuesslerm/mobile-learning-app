import { expect, it } from 'vitest';

import type { WorkspaceTabsPort } from '../../domain/workspaceTabs/tabs';
import { createTerminalConnectionStore } from './terminalConnectionStore';

it('given a subscribed terminal that disconnects, when reconnect is called, then a replacement reports output', async () => {
  const receipts: { output: (text: string, reset: boolean) => void; failed: (message: string) => void; closed: boolean }[] = [];
  const api: Pick<WorkspaceTabsPort, 'terminal'> = {
    async terminal(_pair, _layout, _tab, output, failed) {
      const receipt = { output, failed, closed: false };
      receipts.push(receipt);
      return {
        write() {},
        resize() {},
        close() { receipt.closed = true; },
      };
    },
  };
  const store = createTerminalConnectionStore(
    api,
    { endpoint: 'http://fixture.invalid', token: 'fixture' },
    { checkout: 'checkout', directory: '/fixture', threadId: 'thread', active: 'terminal', tabs: [] },
    { id: 'terminal', resource: 'terminal', title: 'Terminal', kind: 'terminal' },
    () => ({ cols: 80, rows: 24 }),
    { output: '', snapshot: 0 },
  );
  const unsubscribe = store.subscribe(() => {});
  await Promise.resolve();
  receipts[0].failed('Terminal disconnected');
  expect(store.snapshot().error).toBe('Terminal disconnected');

  store.reconnect();
  await Promise.resolve();
  receipts[0].output('stale output', true);
  receipts[1].output('replacement output', true);

  expect(receipts[0].closed).toBe(true);
  expect(receipts[1].closed).toBe(false);
  expect(store.snapshot()).toMatchObject({ error: '', ready: true, output: 'replacement output' });
  unsubscribe();
});
