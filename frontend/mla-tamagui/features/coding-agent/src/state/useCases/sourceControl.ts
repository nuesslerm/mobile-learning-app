import type { Handler, Message } from '@lib/use-case';

import type {
  CheckoutBranches, CheckoutChanges, CheckoutCommit, CheckoutFile, CheckoutFileRequest, CheckoutHistory, CheckoutPullRequest, HistoryCursor,
} from '../../domain/checkoutHistory';
import { CheckoutHeadChanged } from '../../domain/checkoutHistory';
import type { Pairing } from '../../domain/mobile';
import type { CodingAgentPorts } from '../../domain/ports';

type Desktop = Pick<CodingAgentPorts, 't3Mobile'>;

/** A checkout on a paired desktop. */
export type Checkout = { pair: Pairing; checkoutId: string };
type Read = Checkout & { signal: AbortSignal };

export type LoadChanges = Message<'LoadChanges', Promise<CheckoutChanges>> & Read;
export const loadChangesHandler: Handler<LoadChanges, Desktop> = ({ pair, checkoutId, signal }, { t3Mobile }) => t3Mobile.checkoutChanges(pair, checkoutId, signal);

export type LoadCommit = Message<'LoadCommit', Promise<CheckoutCommit>> & Read & { sha: string };
export const loadCommitHandler: Handler<LoadCommit, Desktop> = ({ pair, checkoutId, sha, signal }, { t3Mobile }) => t3Mobile.checkoutCommit(pair, checkoutId, sha, signal);

/** One changed file as it was and as it is. */
export type LoadFileDiff = Message<'LoadFileDiff', Promise<CheckoutFile>> & Read & { file: CheckoutFileRequest };
export const loadFileDiffHandler: Handler<LoadFileDiff, Desktop> = ({ pair, checkoutId, file, signal }, { t3Mobile }) => t3Mobile.checkoutFile(pair, checkoutId, file, signal);

/** The page of commits at `cursor`. A branch that moved meanwhile is read again from its new head, and then the page does not continue the one before. */
export type LoadHistory = Message<'LoadHistory', Promise<{ page: CheckoutHistory; continues: boolean }>> & Read & { cursor: HistoryCursor | null };
export const loadHistoryHandler: Handler<LoadHistory, Desktop> = async ({ pair, checkoutId, cursor, signal }, { t3Mobile }) => {
  try {
    return { page: await t3Mobile.checkoutHistory(pair, checkoutId, cursor, signal), continues: cursor !== null };
  } catch (cause) {
    if (!(cause instanceof CheckoutHeadChanged) || !cursor || signal.aborted) throw cause;
    return { page: await t3Mobile.checkoutHistory(pair, checkoutId, null, signal), continues: false };
  }
};

export type ListBranches = Message<'ListBranches', Promise<CheckoutBranches>> & Read;
export const listBranchesHandler: Handler<ListBranches, Desktop> = ({ pair, checkoutId, signal }, { t3Mobile }) => t3Mobile.checkoutBranches(pair, checkoutId, signal);

export type SwitchBranch = Message<'SwitchBranch', Promise<{ branch: string; head: string }>> & Read & { branch: string };
export const switchBranchHandler: Handler<SwitchBranch, Desktop> = ({ pair, checkoutId, branch, signal }, { t3Mobile }) =>
  t3Mobile.switchCheckoutBranch(pair, checkoutId, branch, signal);

export type LoadPullRequest = Message<'LoadPullRequest', Promise<CheckoutPullRequest>> & Read;
export const loadPullRequestHandler: Handler<LoadPullRequest, Desktop> = ({ pair, checkoutId, signal }, { t3Mobile }) => t3Mobile.checkoutPullRequest(pair, checkoutId, signal);

/** Says which pull request belongs to a checkout. */
export type LinkPullRequest = Message<'LinkPullRequest', Promise<CheckoutPullRequest>> & Checkout & { number: number };
export const linkPullRequestHandler: Handler<LinkPullRequest, Desktop> = ({ pair, checkoutId, number }, { t3Mobile }) =>
  t3Mobile.linkCheckoutPullRequest(pair, checkoutId, number);
