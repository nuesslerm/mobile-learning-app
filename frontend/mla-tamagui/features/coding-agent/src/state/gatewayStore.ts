import { create } from 'zustand';

import type { CodingAgentTransport, OrchestrationGateway, OrchestrationGatewayStatus } from '../domain/ports';

type GatewayState = {
  gateway: OrchestrationGateway | null;
  transport: CodingAgentTransport | null;
  status: OrchestrationGatewayStatus;
};

/** The connection to an orchestration server. No screen opens one today, so it stays empty outside tests. */
export const useGatewayStore = create<GatewayState>(() => ({ gateway: null, transport: null, status: 'idle' }));
