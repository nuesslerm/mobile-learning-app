import type { Choice, SkinId } from '@lib/skin';

export const DESIGN_NAMES: Record<SkinId, string> = {
  tamagui: 'App',
  orca: 'Orca',
  rn: 'React Native',
  shadcn: 'shadcn',
};

export function skinChoicesFor(available: readonly SkinId[]): Choice[] {
  return available.map((id) => ({ value: id, label: DESIGN_NAMES[id] }));
}

export function appearanceHintCopy(multiSkinAvailable: boolean): string {
  if (multiSkinAvailable) {
    return 'Preview a different design on the current page.';
  }
  return "The design is part of the build: App is this app's own look, Orca mirrors the Orca app. Another design is another build of the app.";
}
