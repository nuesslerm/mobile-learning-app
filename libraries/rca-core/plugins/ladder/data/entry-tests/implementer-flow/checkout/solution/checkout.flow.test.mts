import assert from 'node:assert/strict';
import { test } from 'node:test';
import { checkout } from './checkout.mts';

function world({ accepted = true, places = true } = {}) {
  const seen = [];
  return {
    seen,
    payments: {
      charge: async (asked) => { seen.push(['charge', asked]); return { accepted, id: 'ch1' }; },
      refund: async (id) => { seen.push(['refund', id]); },
    },
    orders: { place: async (order) => { seen.push(['place', order]); if (!places) throw new Error('down'); return { id: 'o1' }; } },
  };
}
const cart = (...lines) => ({ customer: 'c', lines: lines.map(([price, quantity]) => ({ price, quantity })) });

test('an empty cart charges nothing', async () => {
  const w = world();
  assert.deepEqual(await checkout(cart(), w), { ok: false, reason: 'empty' });
  assert.deepEqual(w.seen, []);
});
for (const [lines, amount] of [[[[300, 3]], 900], [[[5000, 2]], 9000], [[[10001, 1]], 9000]]) {
  test(`charges ${amount} and then places the order`, async () => {
    const w = world();
    const given = cart(...lines);
    assert.deepEqual(await checkout(given, w), { ok: true, orderId: 'o1' });
    assert.deepEqual(w.seen, [['charge', { customer: 'c', amount }], ['place', { customer: 'c', lines: given.lines, chargeId: 'ch1' }]]);
  });
}
test('a declined charge places no order', async () => {
  const w = world({ accepted: false });
  assert.deepEqual(await checkout(cart([1, 1]), w), { ok: false, reason: 'declined' });
  assert.deepEqual(w.seen.map(([what]) => what), ['charge']);
});
test('a failed order is refunded', async () => {
  const w = world({ places: false });
  assert.deepEqual(await checkout(cart([1, 1]), w), { ok: false, reason: 'not placed' });
  assert.deepEqual(w.seen.at(-1), ['refund', 'ch1']);
});
