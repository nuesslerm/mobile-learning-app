import type { Handler, Message } from '@lib/use-case';

import type { Journal } from '../../domain/journal';
import type { Connection, ReaderPorts } from '../../domain/ports';

/** The connection of the last visit and what was read over it. */
export type RestoreReader = Message<'RestoreReader', Promise<{ pair: Connection; book?: Journal } | undefined>>;
export const restoreReaderHandler: Handler<RestoreReader, Pick<ReaderPorts, 'restore' | 'saved'>> = async (_, { restore, saved }) => {
  const pair = await restore();
  return pair && { pair, book: await saved(pair) };
};

export type PairReader = Message<'PairReader', Promise<Connection>> & { host: string; code: string };
export const pairReaderHandler: Handler<PairReader, Pick<ReaderPorts, 'connect'>> = ({ host, code }, { connect }) => connect(host, code);

export type SaveJournal = Message<'SaveJournal', void> & { pair: Connection; book: Journal };
export const saveJournalHandler: Handler<SaveJournal, Pick<ReaderPorts, 'save'>> = ({ pair, book }, { save }) => save(pair, book);
