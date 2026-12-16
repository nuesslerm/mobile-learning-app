import { describe, expect, it } from 'vitest';
import { createSpanEvents, type EndedSpan } from '../spanEvents';

const span = (over: Partial<EndedSpan>): EndedSpan => ({ name: 'GET /api/items', startUnixNano: '1000000000', endUnixNano: '1040000000', error: false, attributes: {}, ...over });

function rig() {
  let emit: (s: EndedSpan) => void = () => {};
  const tally = createSpanEvents((listener) => { emit = listener; return () => {}; }, (s) => s.attributes['http.url'] === 'perf');
  return { tally, emit: (s: EndedSpan) => emit(s) };
}

describe('span events', () => {
  it('given a finished span when drained then it is a trace event with start and duration in ms', () => {
    const { tally, emit } = rig();
    emit(span({}));
    expect(tally.drain()).toEqual([{ t: 1000, durationMs: 40, name: 'GET /api/items', error: false }]);
  });

  it('given a drain when drained again then the events are gone', () => {
    const { tally, emit } = rig();
    emit(span({}));
    tally.drain();
    expect(tally.drain()).toEqual([]);
  });

  it('given a span that is the perf stream own traffic when it ends then it is not an event', () => {
    const { tally, emit } = rig();
    emit(span({ attributes: { 'http.url': 'perf' } }));
    expect(tally.drain()).toEqual([]);
  });
});
