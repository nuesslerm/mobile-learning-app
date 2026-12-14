import * as orca from '@lib/orca-skin';
import * as rn from '@lib/rn-skin';
import * as shadcn from '@lib/shadcn-skin';
import * as tamagui from '@lib/tamagui-skin';
import { describe, expect, it } from 'vitest';

const orcaEntries: Record<string, unknown> = { ...orca.orcaSkin };
const tamaguiEntries: Record<string, unknown> = { ...tamagui.tamaguiSkin };
const SKINS = {
  orca: { entries: orcaEntries, exports: Object.keys(orca) },
  tamagui: { entries: tamaguiEntries, exports: Object.keys(tamagui) },
  rn: { entries: { ...rn.rnSkin } as Record<string, unknown>, exports: Object.keys(rn) },
  shadcn: { entries: { ...shadcn.shadcnSkin } as Record<string, unknown>, exports: Object.keys(shadcn) },
};

// What `rn` and `shadcn` still take from Orca (issue #134). This list only shrinks: a group written for a skin leaves it, and an empty list is the finish.
const STILL_ORCAS: Record<'rn' | 'shadcn', string[]> = {
  rn: ['AppearanceSettings', 'BarChart', 'BrandMark', 'ChatImage', 'ChatImageViewer', 'ChatMessageMeta', 'ChatMessageText', 'ChatSizeControl', 'ChatSpacingControl', 'ChatSurface', 'ChatTextPreview', 'ChatToolActivity', 'Composer', 'ComposerAddButton', 'ComposerOptions', 'ComposerSendButton', 'ComposerSuggestionList', 'HomeActionSheet', 'HomeAgentSection', 'HomeEmptyState', 'HomeSearchField', 'HomeSettingsGroup', 'HomeSettingsNote', 'HomeSettingsRow', 'HomeSettingsScreen', 'HomeSettingsSectionTitle', 'HomeSettingsSpacer', 'HomeSurface', 'HomeTabBar', 'HomeTabHeader', 'HostWorkspaceList', 'LaneChart', 'LineChart', 'MessageBubble', 'NewTabSheet', 'NotificationChoices', 'OnboardingChoice', 'OptionSheet', 'PairDesktopButton', 'PairedDesktops', 'PairingCodeSheet', 'PairingScreen', 'PieChart', 'SessionHeader', 'SessionTabsSheet', 'SourceControl', 'Sparkline', 'StackedBarChart', 'TimeSeriesChart', 'UnpairedHome', 'WorkspaceActions', 'WorkspaceOptions', 'WorkspaceTabControl', 'WorkspaceTabIcon', 'WorkspaceTabInput', 'WorkspaceTabText'],
  shadcn: ['AppearanceSettings', 'BarChart', 'BrandMark', 'ChatImage', 'ChatImageViewer', 'ChatMessageMeta', 'ChatMessageText', 'ChatSizeControl', 'ChatSpacingControl', 'ChatSurface', 'ChatTextPreview', 'ChatToolActivity', 'Composer', 'ComposerAddButton', 'ComposerOptions', 'ComposerSendButton', 'ComposerSuggestionList', 'HomeActionSheet', 'HomeAgentSection', 'HomeEmptyState', 'HomeSearchField', 'HomeSettingsGroup', 'HomeSettingsNote', 'HomeSettingsRow', 'HomeSettingsScreen', 'HomeSettingsSectionTitle', 'HomeSettingsSpacer', 'HomeSurface', 'HomeTabBar', 'HomeTabHeader', 'HostWorkspaceList', 'LaneChart', 'LineChart', 'MessageBubble', 'NewTabSheet', 'NotificationChoices', 'OnboardingChoice', 'OptionSheet', 'PairDesktopButton', 'PairedDesktops', 'PairingCodeSheet', 'PairingScreen', 'PieChart', 'SessionHeader', 'SessionTabsSheet', 'SourceControl', 'Sparkline', 'StackedBarChart', 'TimeSeriesChart', 'UnpairedHome', 'WorkspaceActions', 'WorkspaceOptions', 'WorkspaceTabControl', 'WorkspaceTabIcon', 'WorkspaceTabInput', 'WorkspaceTabText'],
};

describe('The four skins', () => {
  it('Given a skin package, when it is imported, then it exposes its skin, its root provider and its theme provider and nothing else', () => {
    expect(SKINS.orca.exports).toEqual(expect.arrayContaining(['OrcaRootProvider', 'OrcaThemeProvider', 'orcaSkin']));
    expect(SKINS.tamagui.exports.sort()).toEqual(['TamaguiRootProvider', 'TamaguiThemeProvider', 'tamaguiSkin']);
    expect(SKINS.rn.exports.sort()).toEqual(['RnRootProvider', 'RnThemeProvider', 'rnSkin']);
    expect(SKINS.shadcn.exports.sort()).toEqual(['ShadcnRootProvider', 'ShadcnThemeProvider', 'shadcnSkin']);
  });

  it('Given the four skins, when their entries are listed, then each implements every entry of the contract', () => {
    const entries = Object.keys(orca.orcaSkin).sort();

    for (const skin of Object.values(SKINS)) {
      expect(Object.keys(skin.entries).sort()).toEqual(entries);
      expect(entries.filter((entry) => typeof skin.entries[entry] !== 'function' && typeof skin.entries[entry] !== 'object')).toEqual([]);
    }
  });

  it('Given the Tamagui skin, when its entries are compared with the Orca skin, then it borrows none', () => {
    const borrowed = Object.entries(tamaguiEntries)
      .filter(([entry, component]) => component === orcaEntries[entry])
      .map(([entry]) => entry)
      .sort();

    expect(borrowed).toEqual([]);
  });

  it.each(['rn', 'shadcn'] as const)('Given the %s skin, when its entries are compared with Orca and Tamagui, then it borrows only what is still listed', (name) => {
    const entries = SKINS[name].entries;
    const borrowed = Object.keys(entries)
      .filter((entry) => entries[entry] === orcaEntries[entry] || entries[entry] === tamaguiEntries[entry])
      .sort();

    expect(borrowed).toEqual([...STILL_ORCAS[name]].sort());
  });
});
