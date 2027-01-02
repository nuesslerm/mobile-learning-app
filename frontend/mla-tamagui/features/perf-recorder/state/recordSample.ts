import type { Handler, Message } from '@lib/use-case';

import type { RecorderPorts } from '../domain/ports';

/** Reads the metrics, drains what was rendered and what happened since the last sample, and sends them as one sample. */
export type RecordSample = Message<'RecordSample', Promise<void>>;

export const recordSampleHandler: Handler<RecordSample, RecorderPorts> = (_, { metrics, renders, events, sink, clock }) =>
  sink.send([{ t: clock.now(), ...metrics.read(), ...renders.drain(), events: events.drain() }]);
