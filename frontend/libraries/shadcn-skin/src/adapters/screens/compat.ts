import { shadcnPalettes, shadcnRadii, shadcnSpacing, useShadcnScheme } from '../theme/palette';

export const homePalettes = shadcnPalettes;
export const homeSpacing = shadcnSpacing;
export const homeRadii = shadcnRadii;
export const useOrcaScheme = useShadcnScheme;

export function useChatPalette() {
  return shadcnPalettes[useShadcnScheme()];
}
