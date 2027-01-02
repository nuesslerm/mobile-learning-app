import { answer, must } from './kit.mts';

const lines = answer.trim().split('\n').filter((l) => l.trim() !== '');
const labels = ['Start', 'End', 'Duration', 'Cause', 'Effect'];
const said = lines.map((l) => l.replace(/[*_`]/g, '').match(/^\s*[-+]?\s*(\w+):\s*(.+)$/) ?? [l, '', '']);
must(`the labels are ${said.map(([, label]) => label)}`, said.map(([, label]) => label).join() === labels.join());
const [start, end, duration, cause, effect] = labels.map((l) => said.find(([, label]) => label === l)?.[2] ?? '');
must(`Start: ${start}`, /^22:11\b/.test(start));
must(`End: ${end}`, /^22:29\b/.test(end));
must(`Duration: ${duration}`, /\b(18|19)\b/.test(duration));
must(`Cause: ${cause}`, /full|no (free )?space|out of (disk )?space/i.test(cause) && !/release|deploy|mail/i.test(cause));
must(`Effect: ${effect}`, /\b84\b/.test(effect));
