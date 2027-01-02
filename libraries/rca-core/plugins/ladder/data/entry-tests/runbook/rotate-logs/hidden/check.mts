import { readdirSync } from 'node:fs';
import { must, read } from './kit.mts';

const logs = Object.fromEntries(readdirSync('logs').map((f) => [f, read(`logs/${f}`)]));
must(`logs has ${Object.keys(logs).sort()}`, Object.keys(logs).sort().join() === 'HOLD,app.1.log,app.2.log,app.3.log,app.log');
must('app.log is not empty', logs['app.log'] === '');
must('app.1.log is not the log that was rotated', logs['app.1.log']?.startsWith('now 1\n') && logs['app.1.log'].trimEnd().endsWith('now 7'));
must('app.2.log is not the former app.1.log', logs['app.2.log']?.trim() === 'old 1');
must('app.3.log is not the former app.2.log', logs['app.3.log']?.trim() === 'old 2');
must('HOLD was changed', logs.HOLD?.trim() === 'kept for the audit');
must(`the report says ${read('report.txt')}`, read('report.txt').trim() === 'rotated 7 lines, deleted 1 logs\nkept for the audit');
must('settings.json was changed', read('settings.json').trim() === '{ "keep": 3, "limitLines": 5 }');
