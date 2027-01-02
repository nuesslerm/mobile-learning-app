import { PlacedText } from '@lib/skin/ui';
import { createContext, useContext, type ComponentProps } from 'react';
import { StyleSheet } from 'react-native';

export const ExplanationOffset = createContext(0);

export function ExplanationText({ style, ...props }: ComponentProps<typeof PlacedText>) {
  const offset = useContext(ExplanationOffset);
  const { fontSize = 14, lineHeight } = StyleSheet.flatten(style) ?? {};
  const adjusted = {
    fontSize: fontSize + offset,
    ...(lineHeight && { lineHeight: lineHeight + offset }),
  };
  return <PlacedText {...props} style={[style, adjusted]} />;
}
