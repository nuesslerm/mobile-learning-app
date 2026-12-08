import type { ComponentProps, ReactNode } from 'react';
import { createElement } from 'react';
import { View } from 'react-native-web';

import type { StubOf } from './types';

// The real package is plain JavaScript off iOS (a View, and false for both checks); setLiquidGlass in the harness turns the native branch on.
const available = () => (globalThis as { __flowGlass?: { available?: boolean } }).__flowGlass?.available === true;
const styleOf = (value: unknown) => (typeof value === 'object' && value !== null ? (value as { style?: unknown }).style : value) ?? 'regular';

type GlassProps = Omit<ComponentProps<typeof View>, 'children'> & {
  glassEffectStyle?: unknown; tintColor?: unknown; isInteractive?: boolean; colorScheme?: string; spacing?: number; children?: ReactNode;
};

const GlassView = ({ glassEffectStyle, tintColor, isInteractive, colorScheme, children, ...rest }: GlassProps) =>
  createElement(
    View,
    {
      ...rest,
      dataSet: available()
        ? { glassStyle: styleOf(glassEffectStyle), glassTint: tintColor === undefined ? undefined : String(tintColor), glassInteractive: String(isInteractive === true), glassColorScheme: colorScheme ?? 'auto' }
        : undefined,
    } as ComponentProps<typeof View>,
    children
  );
const GlassContainer = ({ spacing, children, ...rest }: GlassProps) =>
  createElement(View, { ...rest, dataSet: available() ? { glassContainer: 'true', glassSpacing: String(spacing ?? 0) } : undefined } as ComponentProps<typeof View>, children);

const mod = { GlassView, GlassContainer, isLiquidGlassAvailable: available, isGlassEffectAPIAvailable: available } satisfies StubOf<typeof import('expo-glass-effect')>;

export default mod;
export const { isLiquidGlassAvailable, isGlassEffectAPIAvailable } = mod;
export { GlassView, GlassContainer };
