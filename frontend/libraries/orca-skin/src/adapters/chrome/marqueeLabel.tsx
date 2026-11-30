import type { MarqueeLabelProps } from '@lib/skin';
import { Text } from 'react-native';

/** Orca cuts a long line short where the other skin scrolls it. */
export function MarqueeLabel(props: MarqueeLabelProps) {
  return (
    <Text numberOfLines={1} style={props.textStyle}>
      {props.label}
    </Text>
  );
}
