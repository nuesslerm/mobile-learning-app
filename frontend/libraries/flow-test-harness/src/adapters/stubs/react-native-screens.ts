import type { ReactNode } from 'react';
import { Fragment, createElement } from 'react';

import type { StubOf } from './types';

// react-native-screens ships Flow-typed entry points jsdom cannot parse; on web its overlay is a plain wrapper.
const Passthrough = (props: { children?: ReactNode }) => createElement(Fragment, null, props.children);
const mod = {
  FullWindowOverlay: Passthrough,
  Screen: Passthrough,
  ScreenContainer: Passthrough,
  ScreenStack: Passthrough,
  enableScreens: () => {},
  enableFreeze: () => {},
  screensEnabled: () => false,
} satisfies StubOf<typeof import('react-native-screens')>;

export default mod;
export const { FullWindowOverlay, Screen, ScreenContainer, ScreenStack, enableScreens, enableFreeze, screensEnabled } = mod;
