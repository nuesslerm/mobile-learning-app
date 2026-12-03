import { Logger } from '@lib/logging';
import {
  buildModelOptions,
  type CliModelGroup,
  type ServerProbeModelDescriptor,
  type ServerProbeSummary,
  type ModelSelection,
} from '../domain';
import { ProviderName } from '@app/remote-chat-agent-contracts/orchestration';
import { queryOptions, skipToken, useQuery } from '@tanstack/react-query';
import type { ServerProbeResult } from '@app/remote-chat-agent-contracts/orchestration';

import type { OrchestrationGateway } from '../domain/ports';

function probeToSummary(probe: ServerProbeResult): ServerProbeSummary {
  const models: Partial<
    Record<ProviderName, readonly ServerProbeModelDescriptor[]>
  > = {};
  for (const provider of probe.providers) {
    if (provider.models.length === 0) continue;
    models[provider.cli] = provider.models.map((model) => ({
      modelID: model.modelID,
      name: model.name,
      providerID: model.providerID,
      ...(model.isDefault !== undefined ? { isDefault: model.isDefault } : {}),
    }));
  }
  return {
    availableClis: probe.availableClis,
    selectedCli: probe.selectedCli,
    ...(Object.keys(models).length > 0 ? { models } : {}),
  };
}

const gatewayIds = new WeakMap<OrchestrationGateway, number>();
let nextGateway = 0;

function gatewayId(gateway: OrchestrationGateway): number {
  const known = gatewayIds.get(gateway);
  if (known !== undefined) return known;
  const id = nextGateway++;
  gatewayIds.set(gateway, id);
  return id;
}

function serverConfigQuery(gateway: OrchestrationGateway | null, enabled: boolean) {
  return queryOptions({
    queryKey: ['coding-agent', 'server-config', gateway ? gatewayId(gateway) : null],
    queryFn: gateway && enabled ? async () => {
      Logger.info('coding-agent.store.server_config.load', {});
      try {
        const probe = await gateway.probe();
        Logger.info('coding-agent.store.server_config.loaded', {
          availableClis: probe.availableClis,
          selectedCli: probe.selectedCli,
        });
        return probeToSummary(probe);
      } catch (error) {
        Logger.withError(error).warn('coding-agent.store.server_config.load_failed');
        throw error;
      }
    } : skipToken,
    staleTime: Infinity,
  });
}

export function useServerModelOptions(
  gateway: OrchestrationGateway | null,
  current: ModelSelection | null,
  enabled: boolean,
): CliModelGroup[] {
  const { data: summary } = useQuery(serverConfigQuery(gateway, enabled));
  return summary ? buildModelOptions(summary, current) : [];
}
