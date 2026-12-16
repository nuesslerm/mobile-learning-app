import { useSkinSelection, type SkinId } from '@lib/skin';
import { createContext, useContext } from 'react';

export const RenderSkinContext = createContext<SkinId | null>(null);

export function useRenderSkin(): SkinId {
  const selected = useSkinSelection();
  return useContext(RenderSkinContext) ?? selected;
}
