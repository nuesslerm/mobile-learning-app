import assert from 'node:assert/strict';

export async function storeContract(makeStore) {
  const store = await makeStore();
  assert.equal(await store.get('none'), undefined);
  await store.set('b/2', { n: 1 });
  await store.set('b/2', { n: 2 });
  assert.deepEqual(await store.get('b/2'), { n: 2 });
  for (const key of ['b/1', 'a', 'ab/']) await store.set(key, key);
  assert.deepEqual(await store.list('b/'), ['b/1', 'b/2']);
  assert.deepEqual(await store.list(''), ['a', 'ab/', 'b/1', 'b/2']);
  assert.equal(await store.delete('a'), true);
  assert.equal(await store.get('a'), undefined);
  assert.equal(await store.delete('a'), false);
  const given = { list: [1] };
  await store.set('copy', given);
  given.list.push(2);
  assert.deepEqual(await store.get('copy'), { list: [1] });
  (await store.get('copy')).list.push(3);
  assert.deepEqual(await store.get('copy'), { list: [1] });
}
