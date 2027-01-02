import type { Handler, Message } from '@lib/use-case';

import type { OpenProblems, ReaderPorts } from '../../domain/ports';
import type { ProblemFeed, Submission } from '../../domain/problems';

type Feed = { feed: ProblemFeed };
type Opened = Parameters<OpenProblems>;

/** Follows the problems of a connection. Nothing to follow when this reader answers by itself. */
export type FollowProblems = Message<'FollowProblems', ProblemFeed | undefined> & { pair: Opened[0]; receive: Opened[1]; warning: Opened[2]; progress: Opened[3]; offline?: Opened[4]; deployment?: Opened[5] };
export const followProblemsHandler: Handler<FollowProblems, Pick<ReaderPorts, 'openProblems'>> = ({ pair, receive, warning, progress, offline, deployment }, { openProblems }) =>
  openProblems?.(pair, receive, warning, progress, offline, deployment);

export type UnfollowProblems = Message<'UnfollowProblems', void> & Feed;
export const unfollowProblemsHandler: Handler<UnfollowProblems> = ({ feed }) => feed.close();

export type SubmitCapture = Message<'SubmitCapture', Promise<void>> & Feed & { capture: Submission };
export const submitCaptureHandler: Handler<SubmitCapture> = ({ feed, capture }) => feed.submit(capture);

/** Tells the other screens which answer is being read. */
export type SelectAnswer = Message<'SelectAnswer', void> & Feed & { id: string };
export const selectAnswerHandler: Handler<SelectAnswer> = ({ feed, id }) => feed.select(id);

export type RetryAnswer = Message<'RetryAnswer', void> & Feed & { id: string };
export const retryAnswerHandler: Handler<RetryAnswer> = ({ feed, id }) => feed.retry(id);

export type RetryDelivery = Message<'RetryDelivery', void> & Feed;
export const retryDeliveryHandler: Handler<RetryDelivery> = ({ feed }) => feed.retryDelivery?.();
