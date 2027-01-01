import type { Handler, Message } from '@lib/use-case';

import type { DispatchRunDetail, DispatchRunMeta } from '../../domain/dispatchRuns';
import type { CodingAgentPorts, DispatchRunsGateway } from '../../domain/ports';

type Runs = Pick<CodingAgentPorts, 'dispatchRuns'>;

function configured(dispatchRuns: DispatchRunsGateway | undefined): DispatchRunsGateway {
  if (!dispatchRuns) throw new Error('This build has no agent to ask for runs.');
  return dispatchRuns;
}

export type ListDispatchRuns = Message<'ListDispatchRuns', Promise<DispatchRunMeta[]>>;
export const listDispatchRunsHandler: Handler<ListDispatchRuns, Runs> = async (_, { dispatchRuns }) => configured(dispatchRuns).listRuns();

export type LoadDispatchRun = Message<'LoadDispatchRun', Promise<DispatchRunDetail>> & { runId: string };
export const loadDispatchRunHandler: Handler<LoadDispatchRun, Runs> = async ({ runId }, { dispatchRuns }) => configured(dispatchRuns).getRun(runId);
