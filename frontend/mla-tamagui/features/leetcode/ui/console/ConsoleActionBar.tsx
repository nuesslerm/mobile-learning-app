import { useSkinTheme } from '@lib/skin';
import { View } from 'react-native';

import { ConsoleActions, type ConsoleActionsProps } from './ConsoleActions';

/** The bar above the keyboard's symbol toolbar: its own row, not a rail (a rail is a horizontal scroller). */
export function ConsoleActionBar({
  backgroundColor,
  ...props
}: Omit<ConsoleActionsProps, 'variant'> & { backgroundColor?: string }) {
  const { colors } = useSkinTheme();
  return (
    <View testID="ConsoleActionBar" style={[{ paddingHorizontal: 13, paddingVertical: 6, backgroundColor: colors.bgGroup, borderTopWidth: backgroundColor ? 0 : 1, borderColor: colors.borderSubtle }, { backgroundColor }]}>
      <ConsoleActions variant="bar" {...props} />
    </View>
  );
}
