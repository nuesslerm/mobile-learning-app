import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

test('a list is kept from one command to the next', () => {
  const directory = mkdtempSync(join(tmpdir(), 'todo-'));
  const todo = (...args) => {
    const r = spawnSync(process.execPath, ['todo.mts', ...args], { encoding: 'utf8', env: { ...process.env, TODO_FILE: join(directory, 'list.json') } });
    return [r.status, r.stdout, r.stderr];
  };
  try {
    assert.deepEqual(todo('add', 'buy', 'milk'), [0, 'added 1\n', '']);
    todo('add', 'call');
    assert.deepEqual(todo('add', 'write'), [0, 'added 3\n', '']);
    assert.deepEqual(todo('done', '1'), [0, 'done 1\n', '']);
    assert.deepEqual(todo('remove', '3'), [0, 'removed 3\n', '']);
    assert.deepEqual(todo('add', 'rest'), [0, 'added 4\n', '']);
    const list = [0, '[x] 1 buy milk\n[ ] 2 call\n[ ] 4 rest\n2 open\n', ''];
    assert.deepEqual(todo('list'), list);
    assert.deepEqual(todo('remove', '3'), [1, '', 'no task 3\n']);
    assert.deepEqual(todo('done', '9'), [1, '', 'no task 9\n']);
    assert.deepEqual(todo('list'), list);
    assert.equal(todo('fly')[0], 2);
  } finally {
    rmSync(directory, { recursive: true });
  }
});
