import { tracedPort } from '@lib/tracing';
import { describe, expect, expectTypeOf, it } from 'vitest';
import { traceUseCases } from '../testing';
import { bindUseCases, type AnswerOf, type Handler, type Message } from './useCase';

type Shelf = { find(id: string): Promise<string>; count(): number };
type Mail = { send(text: string): Promise<void> };

type LendBook = Message<'LendBook', Promise<string>> & { id: string };
type CountBooks = Message<'CountBooks', number>;

const lendBookHandler: Handler<LendBook, { shelf: Shelf; mail: Mail }> = async ({ id }, { shelf, mail }) => {
  const title = await shelf.find(id);
  await mail.send(`Lent: ${title}`);
  return title;
};
const countBooksHandler: Handler<CountBooks, { shelf: Shelf }> = (_, { shelf }) => shelf.count();
const handlers = { LendBook: lendBookHandler, CountBooks: countBooksHandler };

function library(find: Shelf['find'] = async (id) => `Book ${id}`) {
  const sent: string[] = [];
  const shelf = tracedPort<Shelf>({ find, count: () => 3 }, 'shelf');
  const mail = tracedPort<Mail>({ send: async (text) => void sent.push(text) }, 'mail');
  return { run: bindUseCases(handlers, { shelf, mail }), sent };
}

describe('bindUseCases', () => {
  it('given a use case that calls two ports one after the other, when it runs, then both calls are below its span', async () => {
    // Given a use case over two traced ports
    const trace = traceUseCases();
    const { run, sent } = library();

    // When it runs
    const title = await run({ kind: 'LendBook', id: '7' });

    // Then the answer is the handler's, and the call after the first await belongs to the same span as the one before
    expect([title, sent]).toEqual(['Book 7', ['Lent: Book 7']]);
    const useCase = trace.spans.find((span) => span.name === 'app.LendBook')!;
    expect(trace.spans.filter((span) => span.parentSpanId === useCase.spanId).map((span) => span.name)).toEqual(['db.shelf.find', 'db.mail.send']);
    expect(useCase).toMatchObject({ attributes: { 'app.use_case': 'LendBook', 'app.outcome': 'ok' }, error: false });
  });

  it('given two runs at the same time, when both answer, then each has its own calls', async () => {
    // Given a use case
    const trace = traceUseCases();
    const { run } = library();

    // When it runs twice at once
    await Promise.all([run({ kind: 'LendBook', id: '1' }), run({ kind: 'LendBook', id: '2' })]);

    // Then each of the two traces holds one run with its two calls
    const runs = trace.spans.filter((span) => span.name === 'app.LendBook');
    expect(runs.map(({ traceId }) => trace.spans.filter((span) => span.traceId === traceId).map((span) => span.name).sort())).toEqual([
      ['app.LendBook', 'db.mail.send', 'db.shelf.find'],
      ['app.LendBook', 'db.mail.send', 'db.shelf.find'],
    ]);
  });

  it('given a use case that answers at once, when it runs, then the answer is no promise', () => {
    // Given a use case without waiting
    const trace = traceUseCases();
    const { run } = library();

    // When it runs
    const count = run({ kind: 'CountBooks' });

    // Then the caller has the answer already
    expectTypeOf(count).toEqualTypeOf<number>();
    expect([count, trace.answered()]).toEqual([3, { CountBooks: ['ok'] }]);
  });

  it('given ports that fail, throw at once or are aborted, when the use case runs, then the caller gets the same cause and the outcome says which', async () => {
    // Given a shelf that fails in three ways
    const trace = traceUseCases();
    const lost = new Error('lost');
    const aborted = Object.assign(new Error('aborted'), { name: 'AbortError' });
    const failing = library(() => Promise.reject(lost));
    const cancelled = library(() => Promise.reject(aborted));
    const throwing = bindUseCases({ CountBooks: countBooksHandler }, { shelf: { find: async () => '', count: () => { throw lost; } } });

    // When each runs
    await expect(failing.run({ kind: 'LendBook', id: '1' })).rejects.toBe(lost);
    await expect(cancelled.run({ kind: 'LendBook', id: '1' })).rejects.toBe(aborted);
    expect(() => throwing({ kind: 'CountBooks' })).toThrow(lost);

    // Then the trace tells a failure from a cancelled run
    expect(trace.answered()).toEqual({ CountBooks: ['error'], LendBook: ['error', 'cancelled'] });
    expect(trace.spans.filter((span) => span.name.startsWith('app.')).map((span) => span.error)).toEqual([true, false, true]);
  });

  it('given the types of a feature, when a message, a port or a handler does not fit, then it does not compile', () => {
    const { run } = library();
    expectTypeOf<AnswerOf<Message<'FindShelf', string | undefined>>>().toEqualTypeOf<string | undefined>();
    const neverRun = () => {
      // @ts-expect-error -- no such use case
      void run({ kind: 'BurnBook' });
      // @ts-expect-error -- the message lacks its id
      void run({ kind: 'LendBook' });
      // @ts-expect-error -- the mail port is missing
      bindUseCases(handlers, { shelf: { find: async () => '', count: () => 0 } });
      // @ts-expect-error -- the handler is listed under another name than its message's
      bindUseCases({ Count: countBooksHandler }, { shelf: { find: async () => '', count: () => 0 } });
    };
    expect(neverRun).toBeTypeOf('function');
  });
});
