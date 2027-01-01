import type { ClientOrchestrationCommand, OrchestrationCommandReceipt, ServerProbeResult } from '@app/remote-chat-agent-contracts/orchestration';
import type { Handler, Message } from '@lib/use-case';

import type { OrchestrationGateway } from '../../domain/ports';

/** Asks the server which agents and models it has. */
export type ProbeServer = Message<'ProbeServer', Promise<ServerProbeResult>> & { gateway: OrchestrationGateway };
export const probeServerHandler: Handler<ProbeServer> = ({ gateway }) => gateway.probe();

export type SendThreadCommand = Message<'SendThreadCommand', Promise<OrchestrationCommandReceipt>> & {
  gateway: OrchestrationGateway;
  command: ClientOrchestrationCommand;
};
export const sendThreadCommandHandler: Handler<SendThreadCommand> = ({ gateway, command }) => gateway.dispatch(command);
