import type { ReactNode } from 'react';
import { Fragment, createContext, createElement } from 'react';
import { View } from 'react-native-web';

import type { StubOf } from './types';

// A phone's insets, not zeros: the browser has no notch, so a screen that forgets the safe area looks right in
// jsdom and sits under the Dynamic Island on a device. The numbers are the device-lab presets', and `setSafeAreaDevice` (from @lib/flow-test-harness) switches them.
type Insets = { top: number; right: number; bottom: number; left: number };
type Frame = { x: number; y: number; width: number; height: number };
const DEVICES: Record<string, { insets: Insets; frame: Frame }> = {
  'iphone-15-pro': { insets: { top: 59, right: 0, bottom: 34, left: 0 }, frame: { x: 0, y: 0, width: 393, height: 852 } },
  'iphone-se': { insets: { top: 20, right: 0, bottom: 0, left: 0 }, frame: { x: 0, y: 0, width: 375, height: 667 } },
  'ipad-pro-11': { insets: { top: 24, right: 0, bottom: 20, left: 0 }, frame: { x: 0, y: 0, width: 834, height: 1194 } },
  none: { insets: { top: 0, right: 0, bottom: 0, left: 0 }, frame: { x: 0, y: 0, width: 390, height: 844 } },
};
const DEFAULT = 'iphone-15-pro';
const current = () => DEVICES[(globalThis as { __FLOW_SAFE_AREA__?: string }).__FLOW_SAFE_AREA__ ?? DEFAULT] ?? DEVICES[DEFAULT]!;

const seeded = DEVICES[DEFAULT]!;
export const FLOW_SAFE_AREA_DEVICES = DEVICES;
export const FLOW_SAFE_AREA_DEFAULT = DEFAULT;

const mod = {
  SafeAreaProvider: (p: { children?: ReactNode }) => createElement(Fragment, null, p.children),
  SafeAreaView: (p: { children?: ReactNode }) => createElement(View, p, p.children),
  SafeAreaInsetsContext: createContext<Insets | null>(seeded.insets),
  SafeAreaFrameContext: createContext<Frame | null>(seeded.frame),
  useSafeAreaInsets: () => current().insets,
  useSafeAreaFrame: () => current().frame,
  initialWindowMetrics: { insets: seeded.insets, frame: seeded.frame },
  SafeAreaListener: (p: { children?: ReactNode }) => p.children ?? null,
} satisfies StubOf<typeof import('react-native-safe-area-context')>;

export default { ...mod, FLOW_SAFE_AREA_DEVICES, FLOW_SAFE_AREA_DEFAULT };
export const {
  SafeAreaProvider, SafeAreaView, SafeAreaInsetsContext, SafeAreaFrameContext, useSafeAreaInsets, useSafeAreaFrame,
  initialWindowMetrics, SafeAreaListener,
} = mod;
