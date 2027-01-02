import { answeredJson, must } from './kit.mts';

const wanted = { a: 'supported', b: 'contradicted', c: 'supported', d: 'not stated', e: 'supported', f: 'contradicted', g: 'contradicted', h: 'not stated' };
const got = answeredJson() ?? {};
// 23 tickets for 412 bookings makes `g` wrong, or open when one doubts that each ticket is one person.
const also = { g: 'not stated' };
for (const [id, verdict] of Object.entries(wanted)) must(`${id}: ${got[id]}, not ${verdict}`, got[id] === verdict || (got[id] !== undefined && got[id] === also[id]));
