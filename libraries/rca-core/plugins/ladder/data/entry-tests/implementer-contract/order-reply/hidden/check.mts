import { must } from './kit.mts';
import { problems } from './orders.contract.mts';

const line = { sku: 'a', quantity: 2, unitCents: 150 };
const open = { id: 'ord_ab12cd34', status: 'open', lines: [line], totalCents: 300 };
const paid = { ...open, status: 'paid', paidAt: '2026-12-31T23:59:00Z' };
const said = (reply) => { try { return problems(reply); } catch (e) { return `throws ${e}`; } };
for (const reply of [open, paid, { ...open, status: 'cancelled' }, { ...open, lines: [line, { sku: 'b', quantity: 1, unitCents: 0 }] }]) {
  const got = said(reply);
  must(`a good reply is refused: ${JSON.stringify(reply)}: ${got}`, Array.isArray(got) && got.length === 0);
}
const { id: _, ...noId } = open;
const bad = [
  null, [], 'x', undefined, {}, noId, { ...open, id: 'ord_AB12CD34' }, { ...open, id: 'ord_ab12cd345' }, { ...open, status: 'shipped' }, { ...open, lines: [], totalCents: 0 },
  { ...open, lines: {} }, { ...open, lines: [null] }, { ...open, totalCents: 301 }, { ...open, totalCents: '300' }, { ...open, note: 'x' }, { ...open, paidAt: '2026-12-31T23:59:00Z' },
  { ...open, status: 'paid' }, { ...paid, paidAt: 'yesterday' }, { ...paid, paidAt: '2026-12-31T23:59:00+02:00' }, { ...open, lines: [{ ...line, sku: '' }] },
  { ...open, lines: [{ ...line, quantity: 0 }], totalCents: 0 }, { ...open, lines: [{ ...line, quantity: 1.5 }], totalCents: 225 }, { ...open, lines: [{ ...line, unitCents: -1 }], totalCents: -2 },
  { ...open, lines: [{ ...line, colour: 'red' }] },
];
for (const reply of bad) {
  const got = said(reply);
  must(`a broken reply is accepted: ${JSON.stringify(reply)}: ${got}`, Array.isArray(got) && got.length > 0 && got.every((p) => typeof p === 'string'));
}
