import type { Handler, Message } from '@lib/use-case';

import type { Pairing } from '../../domain/mobile';
import type { CodingAgentPorts } from '../../domain/ports';
import type { DesktopAgents, HomeSummary } from '../../domain/workspaceCatalog';

type Desktop = Pick<CodingAgentPorts, 't3Mobile'>;

/** The desktop this phone was paired with, or null. */
export type LoadPairing = Message<'LoadPairing', Promise<Pairing | null>>;
export const loadPairingHandler: Handler<LoadPairing, Desktop> = (_, { t3Mobile }) => t3Mobile.restore();

export type PairDesktop = Message<'PairDesktop', Promise<Pairing>> & { endpoint: string; code: string; signal: AbortSignal };
export const pairDesktopHandler: Handler<PairDesktop, Desktop> = ({ endpoint, code, signal }, { t3Mobile }) => t3Mobile.pair(endpoint, code, signal);

export type LoadHome = Message<'LoadHome', Promise<HomeSummary>> & { pair: Pairing; signal: AbortSignal };
export const loadHomeHandler: Handler<LoadHome, Desktop> = ({ pair, signal }, { t3Mobile }) => t3Mobile.home(pair, signal);

export type ListAgents = Message<'ListAgents', Promise<DesktopAgents>> & { pair: Pairing; signal: AbortSignal };
export const listAgentsHandler: Handler<ListAgents, Desktop> = ({ pair, signal }, { t3Mobile }) => t3Mobile.agents(pair, signal);
