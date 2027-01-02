// node todo.mts <command>; the list is kept in the file $TODO_FILE.
// 1. `add <text>` prints `added <n>`; numbers start at 1 and are never given twice, also not after a `remove`.
// 2. `done <n>` prints `done <n>`; `remove <n>` prints `removed <n>`.
// 3. `list` prints `[ ] <n> <text>` or `[x] <n> <text>` a line, in the order of the numbers, and then `<open> open`.
// 4. A number that is not in the list: `no task <n>` on stderr, exit 1, and the list stays as it is.
// 5. An unknown command: exit 2.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';

const file = process.env.TODO_FILE;
const kept = existsSync(file) ? JSON.parse(readFileSync(file, 'utf8')) : { next: 1, tasks: [] };
const save = () => writeFileSync(file, JSON.stringify(kept));
const say = (line) => process.stdout.write(`${line}\n`);
const [command, ...words] = process.argv.slice(2);

function task() {
  const found = kept.tasks.find((t) => t.n === Number(words[0]));
  if (found) return found;
  process.stderr.write(`no task ${words[0]}\n`);
  process.exit(1);
}

if (command === 'add') {
  kept.tasks.push({ n: kept.next, text: words.join(' '), done: false });
  say(`added ${kept.next}`);
  kept.next += 1;
  save();
} else if (command === 'done') {
  task().done = true;
  save();
  say(`done ${words[0]}`);
} else if (command === 'remove') {
  const gone = task();
  kept.tasks = kept.tasks.filter((t) => t !== gone);
  kept.next = Math.max(0, ...kept.tasks.map((t) => t.n)) + 1;
  save();
  say(`removed ${words[0]}`);
} else if (command === 'list') {
  for (const t of kept.tasks) say(`[${t.done ? 'x' : ' '}] ${t.n} ${t.text}`);
  say(`${kept.tasks.filter((t) => !t.done).length} open`);
} else {
  process.exit(2);
}
