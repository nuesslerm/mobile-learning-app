// The drawer stub renders the real react-native-drawer-layout, which resolves only inside the vitest alias graph.
declare module 'react-native-drawer-layout' {
  import type { ComponentType } from 'react';

  export const Drawer: ComponentType<any>;
  export function useDrawerProgress(): unknown;
}
