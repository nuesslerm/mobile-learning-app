import { FlatList, Image, ScrollView, Text, View } from 'react-native-web';

import type { StubOf } from './types';

type Fn = (...args: unknown[]) => unknown;
const noop = () => {};
const val = <T,>(v: T) => ({ value: v });
const identity = <T,>(c: T) => c;
const chain = { duration() { return this; } };

const AnimatedNS = { View, Text, ScrollView, Image, FlatList, createAnimatedComponent: identity };

const mod = {
  useSharedValue: val,
  makeMutable: val,
  useTimestamp: () => val(0),
  useAnimatedStyle: (fn: unknown) => (typeof fn === 'function' ? fn() : {}),
  useDerivedValue: (fn: Fn) => val(fn()),
  useAnimatedScrollHandler: () => noop,
  useAnimatedReaction: noop,
  useFrameCallback: noop,
  useAnimatedRef: () => ({ current: null }),
  withTiming: identity,
  withSpring: identity,
  withDelay: (_d: number, v: unknown) => v,
  withSequence: (...a: unknown[]) => a[a.length - 1],
  withRepeat: identity,
  runOnJS: identity,
  runOnUI: identity,
  interpolate: identity,
  Extrapolation: { CLAMP: 'clamp' },
  Easing: new Proxy({}, { get: () => (x: unknown) => x }),
  createAnimatedComponent: identity,
  cancelAnimation: noop,
  useAnimatedProps: (fn: unknown) => (typeof fn === 'function' ? fn() : {}),
  useReducedMotion: () => false,
  Keyframe: class { duration() { return this; } },
  FadeIn: chain,
  FadeOut: chain,
  Layout: {},
  LinearTransition: {},
} satisfies StubOf<typeof import('react-native-reanimated')>;

// Babel interop may hand `import Animated` the whole module, so the namespace members are named exports too.
export default AnimatedNS;
export { View, Text, ScrollView, Image, FlatList };
export const {
  useSharedValue, makeMutable, useTimestamp, useAnimatedStyle, useDerivedValue, useAnimatedScrollHandler,
  useAnimatedReaction, useFrameCallback, useAnimatedRef, withTiming, withSpring, withDelay, withSequence,
  withRepeat, runOnJS, runOnUI, interpolate, Extrapolation, Easing, createAnimatedComponent, cancelAnimation,
  useAnimatedProps, useReducedMotion, Keyframe, FadeIn, FadeOut, Layout, LinearTransition,
} = mod;
