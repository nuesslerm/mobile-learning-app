import { HOME_SETTINGS_SEPARATOR_INSET } from '@lib/skin';
import { HomeSettingsGroup, HomeSettingsRow, HomeSettingsSpacer } from '@lib/skin/ui';
import { OrcaSettingsScreen } from '../settings/OrcaSettingsScreen';

import {
  ORCA_SETTINGS_EXTERNAL,
  ORCA_SETTINGS_MENU,
} from '../../domain/settingsMenu';
import { useCodingAgentPorts } from '../../state/ports';
import { OrcaAppUpdateSection } from './OrcaAppUpdateSection';
import { useAgentNav } from '../../state/agentNav';

export function OrcaSettingsTab() {
  const nav = useAgentNav();
  const { externalLinks } = useCodingAgentPorts();

  return (
    <OrcaSettingsScreen title="Settings">
      <HomeSettingsGroup separatorInset={HOME_SETTINGS_SEPARATOR_INSET}>
        {ORCA_SETTINGS_MENU.map((item) => (
          <HomeSettingsRow
            key={item.id}
            icon={item.icon}
            label={item.label}
            navigates
            onPress={() => nav.push(item.destination)}
          />
        ))}
      </HomeSettingsGroup>
      <HomeSettingsSpacer />
      <OrcaAppUpdateSection />
      <HomeSettingsSpacer />
      <HomeSettingsGroup separatorInset={HOME_SETTINGS_SEPARATOR_INSET}>
        {ORCA_SETTINGS_EXTERNAL.map((item) => (
          <HomeSettingsRow
            key={item.id}
            icon={item.icon}
            label={item.label}
            onPress={() => void externalLinks.open(item.url)}
          />
        ))}
      </HomeSettingsGroup>
    </OrcaSettingsScreen>
  );
}
