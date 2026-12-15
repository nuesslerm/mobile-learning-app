import type { TextProps } from '@lib/skin';
import type { BoxProps } from '@lib/skin/layout';
import type { ComponentType } from 'react';
import type { ViewStyle } from 'react-native';

import { SKIN_BUNDLES, useOrcaBoxStyle } from './labSkins';
import { useRenderSkin } from './renderSkin';

const LayoutRow = SKIN_BUNDLES!.tamagui.layout.Row as ComponentType<BoxProps & { style?: ViewStyle }>;
const LayoutStack = SKIN_BUNDLES!.tamagui.layout.Stack as ComponentType<BoxProps & { style?: ViewStyle }>;

function useLayoutProps(props: BoxProps, direction: 'row' | 'column') {
  const skin = useRenderSkin();
  const { fill, distribute, children, testID, ...layout } = props;
  const style = useOrcaBoxStyle({ ...layout, grow: fill, justify: distribute }, direction);
  return skin === 'tamagui' ? props : { children, testID, style };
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
