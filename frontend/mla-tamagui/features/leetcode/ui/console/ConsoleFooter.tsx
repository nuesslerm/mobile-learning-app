import { useSkinTheme } from '@lib/skin';
import { View } from 'react-native';

import { ConsoleActions, type ConsoleActionsProps } from './ConsoleActions';

export function ConsoleFooter({ canvas, ...props }: Omit<ConsoleActionsProps, 'variant'>) {
  const { colors } = useSkinTheme();
  return (
    <View style={{ paddingTop: 7, paddingBottom: canvas ? 12 : 13, borderTopWidth: canvas ? 0 : 1, borderColor: colors.borderSubtle }}>
      <ConsoleActions variant="footer" canvas={canvas} {...props} />
    </View>
  );
}
