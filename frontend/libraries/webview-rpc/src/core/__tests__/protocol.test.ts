import { describe, expect, it } from 'vitest';

import { PROTOCOL_VERSION, RpcError, decode, encode } from '../protocol';

describe('rpc protocol', () => {
  it('given a request, when encoded and decoded, then the same message comes back', () => {
    const request = { v: PROTOCOL_VERSION, kind: 'req', id: 4, method: 'ping', params: { a: 1 } } as const;

    expect(decode(encode(request))).toEqual({ type: 'message', message: request });
  });

  it('given text that is not JSON or not this protocol, when decoded, then it is foreign', () => {
    for (const raw of ['not json', '42', 'null', '{"kind":"other","v":1}', '{"kind":"req"}']) {
      expect(decode(raw)).toEqual({ type: 'foreign' });
    }
  });

  it('given one of our messages in another version, when decoded, then the version is named', () => {
    expect(decode('{"kind":"evt","v":9,"topic":"t"}')).toEqual({ type: 'version', version: 9 });
  });

  it('given a failure, when built, then it carries a code to branch on and the remote data', () => {
    const error = new RpcError('remote', 'boom', { why: 1 });

    expect([error.name, error.code, error.message, error.data]).toEqual(['RpcError', 'remote', 'boom', { why: 1 }]);
  });
});
