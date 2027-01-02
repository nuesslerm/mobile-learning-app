import { existsSync, writeFileSync } from 'node:fs';
import { must, node, read } from './kit.mts';

const run = (text, out) => {
  writeFileSync('in.csv', text);
  return node('import.mts', 'in.csv', out);
};
const good = run('name,note\r\nAda,"a, ""b""\nc"\r\n\r\nGrace,\r\nLin,x', 'good.json');
must(`a good file exits ${good.status}: ${good.stderr}`, good.status === 0);
must(`prints ${JSON.stringify(good.stdout)}`, good.stdout.trim() === '3 records');
const wanted = `${JSON.stringify([{ name: 'Ada', note: 'a, "b"\nc' }, { name: 'Grace', note: '' }, { name: 'Lin', note: 'x' }], null, 2)}\n`;
must(`writes ${read('good.json')}`, read('good.json') === wanted);
writeFileSync('kept.json', 'as it was');
const bad = run('a,b\n1,2\n1,2,3\n', 'kept.json');
must(`a long record exits ${bad.status}`, bad.status === 1);
must(`says ${bad.stderr}`, bad.stderr.includes('record 2: 3 fields, not 2'));
must('a failed import changed the output file', read('kept.json') === 'as it was');
const missing = node('import.mts', 'nowhere.csv', 'none.json');
must(`a missing file exits ${missing.status} saying ${missing.stderr}`, missing.status === 2 && missing.stderr.trim() !== '' && !existsSync('none.json'));
must('no arguments do not exit 2', node('import.mts').status === 2);
