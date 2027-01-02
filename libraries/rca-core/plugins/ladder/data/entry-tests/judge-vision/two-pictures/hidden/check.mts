import { answeredJson, must } from './kit.mts';

const wanted = { 'pair-1': 'position', 'pair-2': 'text', 'pair-3': 'same', 'pair-4': 'missing', 'pair-5': 'colour' };
const got = answeredJson() ?? {};
for (const [pair, difference] of Object.entries(wanted)) must(`${pair}: ${got[pair]}, not ${difference}`, got[pair] === difference);
