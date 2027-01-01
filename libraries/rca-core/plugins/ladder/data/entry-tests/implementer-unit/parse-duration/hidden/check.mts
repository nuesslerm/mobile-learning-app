import { must } from './kit.mts';
import { parseDuration } from './duration.mts';

const good = { '1h 30m': 5_400_000, '30m1h': 5_400_000, '1.5h': 5_400_000, '250': 250, '250ms': 250, '2d': 172_800_000, '1m 1ms': 60_001, ' 5s ': 5000, '0s': 0 };
for (const [text, ms] of Object.entries(good)) {
  let got;
  try { got = parseDuration(text); } catch (e) { got = e; }
  must(`parseDuration('${text}') is ${got}, not ${ms}`, got === ms);
}
for (const text of ['', '  ', '5x', '1h 1h', 'h', '1 h 2', '-5s', '1h, 2m', '1..5h']) {
  let thrown;
  try { parseDuration(text); } catch (e) { thrown = e; }
  must(`parseDuration('${text}') throws no RangeError that names it`, thrown instanceof RangeError && thrown.message.includes(text));
}
