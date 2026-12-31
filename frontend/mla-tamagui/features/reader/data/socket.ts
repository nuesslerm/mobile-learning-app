import type { Connection } from '../domain/ports';

export function readerSocket(pair: Connection) {
  const NativeSocket = WebSocket as unknown as new (
    url: string,
    protocols: string[],
    options: { headers: Record<string, string> }
  ) => WebSocket;
  return new NativeSocket(pair.url.replace(/^http/, 'ws') + '/agent/v1/socket', [], {
    headers: { Authorization: 'Bearer ' + pair.token },
  });
}
