import { OrcaRootProvider, OrcaThemeProvider, orcaSkin } from '@lib/orca-skin';
import { TamaguiRootProvider, TamaguiThemeProvider, tamaguiSkin } from '@lib/tamagui-skin';

/** Both skins, for the gallery of a lab build only: it shows either, so one export proves both. No other build loads this file. */
export const LAB_SKINS = {
  tamagui: { skin: tamaguiSkin, Theme: TamaguiThemeProvider, Root: TamaguiRootProvider },
  orca: { skin: orcaSkin, Theme: OrcaThemeProvider, Root: OrcaRootProvider },
};
