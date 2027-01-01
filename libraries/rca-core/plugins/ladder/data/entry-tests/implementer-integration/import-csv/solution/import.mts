import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const [input, output, ...more] = process.argv.slice(2);
const stop = (code, why) => {
  process.stderr.write(`${why}\n`);
  process.exit(code);
};
if (!output || more.length > 0) stop(2, 'usage: node import.mts <in.csv> <out.json>');
if (!existsSync(input)) stop(2, `${input}: no such file`);

const records = [];
let fields = [];
for (const [, quoted, plain, end] of readFileSync(input, 'utf8').matchAll(/(?:"((?:[^"]|"")*)"|([^",\r\n]*))(,|\r?\n|$)/g)) {
  fields.push(quoted === undefined ? plain : quoted.replaceAll('""', '"'));
  if (end === ',') continue;
  if (fields.length > 1 || fields[0] !== '' || quoted !== undefined) records.push(fields);
  fields = [];
}
const [names = [], ...rows] = records;
rows.forEach((row, i) => {
  if (row.length !== names.length) stop(1, `record ${i + 1}: ${row.length} fields, not ${names.length}`);
});
writeFileSync(output, `${JSON.stringify(rows.map((row) => Object.fromEntries(row.map((value, i) => [names[i], value]))), null, 2)}\n`);
process.stdout.write(`${rows.length} records\n`);
