import assert from 'node:assert/strict';
import { once } from 'node:events';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { notesServer } from './server.mts';

async function withServer(directory, use) {
  const server = notesServer(directory).listen(0, '127.0.0.1');
  await once(server, 'listening');
  const at = `http://127.0.0.1:${server.address().port}`;
  const ask = async (method, path, body) => {
    const r = await fetch(at + path, { method, body });
    return [r.status, await r.text()];
  };
  try { await use(ask); } finally { server.closeAllConnections(); server.close(); }
}

test('keeps, lists, replaces and removes notes, and a new server has them', async () => {
  const directory = await mkdtemp(join(tmpdir(), 'notes-'));
  try {
    await withServer(directory, async (ask) => {
      assert.equal((await ask('GET', '/notes/none'))[0], 404);
      for (const [name, body] of [['b', 'one'], ['a', 'two'], ['b', 'three']]) assert.equal((await ask('PUT', `/notes/${name}`, body))[0], 204);
      assert.deepEqual(await ask('GET', '/notes/b'), [200, 'three']);
      assert.deepEqual(await ask('GET', '/notes'), [200, '["a","b"]']);
      for (const name of ['UP', 'a%20b', '..%2Fx']) assert.equal((await ask('PUT', `/notes/${name}`, 'x'))[0], 400);
      assert.deepEqual((await readdir(directory)).sort(), ['a.txt', 'b.txt']);
    });
    await withServer(directory, async (ask) => {
      assert.deepEqual(await ask('GET', '/notes/a'), [200, 'two']);
      assert.equal((await ask('DELETE', '/notes/a'))[0], 204);
      assert.equal((await ask('GET', '/notes/a'))[0], 404);
      assert.equal((await ask('DELETE', '/notes/a'))[0], 404);
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
