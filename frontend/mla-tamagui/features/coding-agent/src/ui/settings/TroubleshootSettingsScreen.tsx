// What the coding agent knows about its own connection, as the original's
// Troubleshooting screen offers it.
//
// Everything here is read from the app's own state: the transport it uses, the
// connection it holds, the server it talks to and whether it holds a token.

import { HOME_SETTINGS_SEPARATOR_INSET_PLAIN } from '@lib/skin';
import { HomeSettingsGroup, HomeSettingsRow } from '@lib/skin/ui';
import { appConfig } from '@lib/app-config';
import { Logger } from '@lib/logging';

import { toWsUrl, wsUrlHost } from '../../domain';
import { useCodingAgentPorts } from '../../state/ports';
import { useTokenStored } from '../../state/useTokenStored';
import { useGatewayStore } from '../../state/gatewayStore';
import { OrcaSettingsScreen } from './OrcaSettingsScreen';

function serverHost(): string {
  const explicit = (appConfig as { codingAgentWsUrl?: string }).codingAgentWsUrl;
  const base = appConfig.agentBaseUrl;
  if (explicit === undefined && base === undefined) {
    return 'Not configured';
  }
  try {
    return wsUrlHost(explicit ?? toWsUrl(base as string));
  } catch (cause) {
    Logger.withError(cause).warn('coding-agent.settings.server_host_unresolved');
    return 'Not configured';
  }
}

export function TroubleshootSettingsScreen() {
  const { tokenStore } = useCodingAgentPorts();
  const status = useGatewayStore((state) => state.status);
  const transport = useGatewayStore((state) => state.transport);
  const tokenStored = useTokenStored(tokenStore);

  return (
    <OrcaSettingsScreen title="Troubleshooting">
      <HomeSettingsGroup separatorInset={HOME_SETTINGS_SEPARATOR_INSET_PLAIN}>
        <HomeSettingsRow label="Connection" value={status} />
        <HomeSettingsRow label="Transport" value={transport ?? 'Not connected'} />
        <HomeSettingsRow label="Server" value={serverHost()} />
        <HomeSettingsRow
          label="Access token"
          value={
            tokenStored === null
              ? 'Reading…'
              : tokenStored
                ? 'Stored'
                : 'Not stored'
          }
        />
      </HomeSettingsGroup>
    </OrcaSettingsScreen>
  );
}
