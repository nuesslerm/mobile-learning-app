import type { Connection } from '../domain/ports';

export function readerSocket(pair: Connection) {
  return new WebSocket(pair.url.replace(/^http/, 'ws') + '/agent/v1/socket', ['rca.v1', 'bearer.' + pair.token]);
}
