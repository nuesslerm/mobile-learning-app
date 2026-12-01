import { useSkinTheme } from '@lib/skin';
import { Platform, View } from 'react-native';
import { useSafeAreaInsets } from 'react-native-safe-area-context';

import { ConsoleActions, type ConsoleActionsProps } from './ConsoleActions';

/** The bar below the editor reserves its space while Console overlays it. */
export function ConsoleDock({
  backgroundColor,
  canvas,
  covered,
  ...props
}: Omit<ConsoleActionsProps, 'variant'> & { backgroundColor?: string; covered: boolean }) {
  const { colors } = useSkinTheme();
  const insets = useSafeAreaInsets();
  const ios = Platform.OS === 'ios';
  const bottomSpacing = ios ? (canvas ? 10 : 12) : 0;
  return (
    <View pointerEvents={covered ? 'none' : 'auto'} aria-hidden={covered} importantForAccessibility={covered ? 'no-hide-descendants' : 'auto'} testID="ConsoleDock" style={[{ paddingHorizontal: 13, paddingTop: 6, backgroundColor: colors.bgBase, borderTopWidth: ios ? 0 : 1, borderColor: colors.borderSubtle }, {
            backgroundColor,
            paddingBottom: Math.max(insets.bottom, 8) + bottomSpacing,
            opacity: covered ? 0 : 1,
          }]}>
      <ConsoleActions variant="bar" canvas={canvas} {...props} />
    </View>
  );
}
