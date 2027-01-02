import { createElement, type ComponentType } from 'react';
import { Platform } from 'react-native';

import type { Skin } from '../ports/Skin';

export const ROOT_MARKER = 'data-ds-root';

/** Members that draw through a portal: their wrapper would stay empty in place, and break hydration where the exported page has no overlay. */
const OVERLAYS: ReadonlySet<string> = new Set<keyof Skin>([
  'AlertDialog', 'BottomSheet', 'ChatImageViewer', 'ComposerOptions', 'ContentDialog', 'HomeActionSheet', 'NewTabSheet', 'OptionSheet',
  'PageSheet', 'PairingCodeSheet', 'PromptDialog', 'SessionTabsSheet', 'Sheet', 'WorkspaceActions', 'WorkspaceOptions',
]);

const BOXLESS = { display: 'contents' } as const;

/** Names a component's root in the web page, on a wrapper that has no box of its own. Off the web it is the component itself. */
export function markRoot<P extends object>(name: string, Component: ComponentType<P>): ComponentType<P> {
  if (Platform.OS !== 'web') return Component;
  function Marked(props: P) {
    return createElement('div', { [ROOT_MARKER]: name, style: BOXLESS }, createElement(Component, props));
  }
  Marked.displayName = `Marked(${name})`;
  return Marked;
}

/** Every member a skin draws in place, marked by its name in the contract. */
export function markRoots(skin: Skin): Skin {
  const marked = Object.entries(skin).map(([name, member]) => [name, OVERLAYS.has(name) ? member : markRoot(name, member as ComponentType<object>)]);
  return Object.fromEntries(marked) as unknown as Skin;
}
