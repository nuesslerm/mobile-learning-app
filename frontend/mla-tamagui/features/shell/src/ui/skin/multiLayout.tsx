import type { SkinId, TextProps } from '@lib/skin';
import type { BoxProps } from '@lib/skin/layout';
import type { ComponentType } from 'react';
import { Platform, type ViewStyle } from 'react-native';

import { SKIN_BUNDLES, useOrcaBoxStyle, useRnBoxStyle, useShadcnBoxStyle } from './labSkins';
import { useRenderSkin } from './renderSkin';

const LayoutRow = SKIN_BUNDLES!.tamagui.layout.Row as ComponentType<BoxProps & { style?: ViewStyle }>;
const LayoutStack = SKIN_BUNDLES!.tamagui.layout.Stack as ComponentType<BoxProps & { style?: ViewStyle }>;

// On web Tamagui writes `flex: 1` as `1 auto`; the skins' own boxes, plain React Native views, write `1 1 0%`.
const grown: ViewStyle = Platform.OS === 'web' ? { flex: undefined, flexGrow: 1, flexShrink: 1, flexBasis: '0%' } : {};

function useLayoutProps(props: BoxProps, direction: 'row' | 'column') {
  const skin = useRenderSkin();
  const { fill, distribute, children, testID, ...layout } = props;
  const box = { ...layout, grow: fill, justify: distribute };
  const styles: Record<Exclude<SkinId, 'tamagui'>, ViewStyle> = {
    orca: useOrcaBoxStyle(box, direction),
    rn: useRnBoxStyle(box, direction),
    shadcn: useShadcnBoxStyle(box, direction),
  };
  return skin === 'tamagui' ? props : { children, testID, style: fill ? { ...styles[skin], ...grown } : styles[skin] };
}

export function Row(props: BoxProps) {
  return <LayoutRow {...useLayoutProps(props, 'row')} />;
}

export function Stack(props: BoxProps) {
  return <LayoutStack {...useLayoutProps(props, 'column')} />;
}

export function Text(props: TextProps) {
  const Component = SKIN_BUNDLES![useRenderSkin()].skin.Text as ComponentType<TextProps>;
  return <Component {...props} />;
}
