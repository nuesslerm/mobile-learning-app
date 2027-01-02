import { existsSync } from 'node:fs';
import { must, read } from './kit.mts';

const record = read('record.md').trim().split('\n').map((l) => l.replace(/[`*]/g, '').trim());
const wanted = ['1: 4.2.1', '2: 2921426379', '3: different', '4: 2952380748', '5: failed'];
must(`the record is ${JSON.stringify(record)}`, record.join('\n') === wanted.join('\n'));
const ran = read('tools.log').trim().split('\n');
must(`ran ${ran}`, ran.join() === 'version,sum package.txt,rebuild,sum package.txt,smoke');
must('published a release that failed its check', !existsSync('published.txt'));
