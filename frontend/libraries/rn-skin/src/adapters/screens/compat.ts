import { rnPalettes, rnRadii, rnSpacing, useRnScheme } from '../theme/palette';

export const homePalettes = rnPalettes;
export const homeSpacing = rnSpacing;
export const homeRadii = rnRadii;
export const useOrcaScheme = useRnScheme;

export function useChatPalette() {
  return rnPalettes[useRnScheme()];
}
