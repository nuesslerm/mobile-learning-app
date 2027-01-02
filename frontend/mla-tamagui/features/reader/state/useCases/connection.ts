import type { Handler, Message } from '@lib/use-case';

import type { Journal } from '../../domain/journal';
import { isTailnet, type Connection, type PairMethod, type ReaderPorts } from '../../domain/ports';

/** The connection of the last visit and what was read over it. */
export type RestoreReader = Message<'RestoreReader', Promise<{ pair: Connection; book?: Journal } | undefined>>;
export const restoreReaderHandler: Handler<RestoreReader, Pick<ReaderPorts, 'restore' | 'saved' | 'connect' | 'defaultServer'>> = async (
  _, { restore, saved, connect, defaultServer }
) => {
  const pair = (await restore(defaultServer)) ?? (defaultServer && isTailnet(defaultServer) ? await connect(defaultServer, '', 'tailscale') : undefined);
  return pair && { pair, book: await saved(pair) };
};

export type PairReader = Message<'PairReader', Promise<Connection>> & { host: string; credential: string; method: PairMethod };
export const pairReaderHandler: Handler<PairReader, Pick<ReaderPorts, 'connect'>> = ({ host, credential, method }, { connect }) => connect(host, credential, method);

export type SaveJournal = Message<'SaveJournal', void> & { pair: Connection; book: Journal };
export const saveJournalHandler: Handler<SaveJournal, Pick<ReaderPorts, 'save'>> = ({ pair, book }, { save }) => save(pair, book);
