// Given a driver and request lines, When they are answered, Then the answer follows mimic-driver/1.
import assert from 'node:assert/strict'
import { test } from 'node:test'
import { answer, ret, type Driver } from '../protocol.ts'

const driver = (over: Partial<Driver> = {}): Driver => ({
  name: 'demo',
  version: '1',
  protocol: 'mimic-driver/1',
  ops: { echo: (input) => ret(input), boom: () => { throw new Error('bad input') } },
  ...over
})

test('Given a hello, When answered, Then the driver names itself and the target version when it has one', async () => {
  assert.deepEqual(await answer(driver({ targetVersion: '9' }), '{"hello":true}'), {
    hello: { driver: { name: 'demo', version: '1', protocol: 'mimic-driver/1' }, coverage: false, target_version: '9' }
  })
})

test('Given a driver with a toolchain lock hash, When hello is answered, Then the hash is reported', async () => {
  const reply = (await answer(driver({ toolchainLockHash: 'abc' }), '{"hello":true}')) as { hello: { driver: Record<string, unknown> } }
  assert.equal(reply.hello.driver.toolchain_lock_hash, 'abc')
})

test('Given an op, When requested, Then the reply carries the id, the steps and an ok outcome', async () => {
  assert.deepEqual(await answer(driver(), '{"id":"1","op":"echo","input":{"a":1}}'), {
    id: '1',
    steps: [{ dir: 'ret', kind: 'json', payload: { a: 1 } }],
    effects: [],
    outcome: { status: 'ok', reference_accepts: true }
  })
})

test('Given an op that throws, When requested, Then the answer is an error naming the op', async () => {
  assert.deepEqual(await answer(driver(), '{"id":"2","op":"boom"}'), { id: '2', error: 'boom: bad input' })
})

test('Given an unknown op, When requested, Then the error lists what the driver has', async () => {
  const reply = (await answer(driver(), '{"id":"3","op":"nope"}')) as { error: string }
  assert.match(reply.error, /unknown op nope \(this driver has: echo, boom\)/)
})

test('Given text that is not JSON or not a request, When answered, Then it is refused without an op running', async () => {
  assert.match(((await answer(driver(), 'nope')) as { error: string }).error, /^not JSON/)
  assert.deepEqual(await answer(driver(), '{"id":4,"op":"echo"}'), { id: null, error: 'not a request: needs a string id and a string op' })
})

test('Given a reset, When the driver resets or fails to, Then it answers ok or the failure', async () => {
  let resets = 0
  assert.deepEqual(await answer(driver({ reset: async () => void resets++ }), '{"reset":true}'), { reset: 'ok' })
  assert.equal(resets, 1)
  assert.deepEqual(await answer(driver({ reset: async () => { throw new Error('stuck') } }), '{"reset":true}'), { id: null, error: 'reset: stuck' })
})
