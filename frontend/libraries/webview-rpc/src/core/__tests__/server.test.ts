import { describe, expect, it } from 'vitest';

import type { RpcTransport } from '../../ports/transport';
import { PROTOCOL_VERSION, RpcError, decode, encode } from '../protocol';
import { createRpcServer } from '../server';
import { waitUntil } from '@lib/waits';

function pair() {
  const sent: string[] = [];
  let receive: (raw: string) => void = () => undefined;
  let stopped = false;
  const transport: RpcTransport = {
    send: (raw: string) => void sent.push(raw),
    listen: (fn: (raw: string) => void) => {
      receive = fn;
      return () => {
        stopped = true;
      };
    },
  } as RpcTransport;
  return { transport, sent, receive: (raw: string) => receive(raw), isStopped: () => stopped };
}

const request = (id: number, method: string, params?: unknown) => encode({ v: PROTOCOL_VERSION, kind: 'req', id, method, params });
const answered = (sent: readonly unknown[], count = 1) => waitUntil(`${count} answer(s) sent`, { deadlineMs: 5000 }, () => (sent.length >= count ? true : undefined));
const reply = (raw: string | undefined) => {
  const decoded = decode(raw ?? '');
  return decoded.type === 'message' ? decoded.message : undefined;
};

describe('rpc server', () => {
  it('given a handler, when a request arrives, then the result is answered under the request id', async () => {
    const t = pair();
    createRpcServer(t.transport, { add: (p) => (p as number[]).reduce((a, b) => a + b, 0) });

    t.receive(request(7, 'add', [1, 2]));
    await answered(t.sent);

    expect(reply(t.sent[0])).toEqual({ v: PROTOCOL_VERSION, kind: 'res', id: 7, ok: true, result: 3 });
  });

  it('given no handler for a method, when requested, then the answer is unknown-method', async () => {
    const t = pair();
    createRpcServer(t.transport, {});

    t.receive(request(1, 'toString'));
    await answered(t.sent);

    expect(reply(t.sent[0])).toMatchObject({ ok: false, error: { code: 'unknown-method' } });
  });

  it('given a handler that throws an RpcError or a plain error, when requested, then the code is kept or becomes remote', async () => {
    const t = pair();
    createRpcServer(t.transport, {
      typed: () => {
        throw new RpcError('timeout', 'slow', 5);
      },
      plain: () => {
        throw new Error('bad');
      },
    });

    t.receive(request(1, 'typed'));
    t.receive(request(2, 'plain'));
    await answered(t.sent, 2);

    expect(t.sent.map(reply)).toMatchObject([{ error: { code: 'timeout', message: 'slow', data: 5 } }, { error: { code: 'remote', message: 'bad' } }]);
  });

  it('given a result JSON cannot encode, when answered, then the caller gets a failure instead of silence', async () => {
    const t = pair();
    createRpcServer(t.transport, { big: () => 1n });

    t.receive(request(3, 'big'));
    await answered(t.sent);

    expect(reply(t.sent[0])).toMatchObject({ id: 3, ok: false, error: { code: 'remote' } });
  });

  it('given foreign text, events and responses, when received, then nothing is answered', async () => {
    const t = pair();
    createRpcServer(t.transport, { x: () => 1 });

    t.receive('hello');
    t.receive(encode({ v: PROTOCOL_VERSION, kind: 'evt', topic: 'x' }));
    // a real request after them: answers go out in order, so anything answered to the foreign messages would come first
    t.receive(request(9, 'x'));
    await answered(t.sent);

    expect(t.sent.map(reply)).toMatchObject([{ id: 9, ok: true }]);
  });

  it('given a server, when it emits and closes, then an event is sent and listening stops', () => {
    const t = pair();
    const server = createRpcServer(t.transport, {});

    server.emit('topic', { n: 1 });
    server.close();

    expect([reply(t.sent[0]), t.isStopped()]).toEqual([{ v: PROTOCOL_VERSION, kind: 'evt', topic: 'topic', data: { n: 1 } }, true]);
  });

  it('given a transport that cannot send, when a request is answered, then onError hears of it', async () => {
    const t = pair();
    const errors: unknown[] = [];
    const broken = { ...t.transport, send: () => { throw new Error('gone'); } } as RpcTransport;
    createRpcServer(broken, { x: () => 1 }, { onError: (e) => errors.push(e) });

    t.receive(request(1, 'x'));
    await answered(errors);

    expect(errors).toHaveLength(1);
  });
});
