import { createContext, createElement, useContext, type ComponentType, type ReactNode } from 'react';

type ThemeComponent = ComponentType<{ children: ReactNode }>;

const ActiveSkinThemeContext = createContext<ThemeComponent | null | undefined>(undefined);

/** The composition root hands over the build's theme provider; a subtree mounts it where its appearance is known. `null` makes the subtree wait. */
export const ActiveSkinThemeProvider = ActiveSkinThemeContext.Provider;

export function SkinThemeBoundary({ children }: { children: ReactNode }) {
  const Theme = useContext(ActiveSkinThemeContext);
  if (Theme === undefined) throw new Error('ActiveSkinThemeProvider is required');
  if (Theme === null) return null;
  return createElement(Theme, null, children);
}
