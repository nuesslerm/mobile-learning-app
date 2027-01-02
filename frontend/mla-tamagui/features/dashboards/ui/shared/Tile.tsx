import { useSkinTheme } from '@lib/skin';
import { Text } from '@lib/skin/layout';
import { View } from 'react-native';

/** A figure on the group surface: a muted label over its value. */
export function Tile({ label, value, testID, minWidth = 96, grow = 1, strong }: { label: string; value: string; testID: string; minWidth?: number; grow?: number; strong?: boolean }) {
  const { colors } = useSkinTheme();
  return (
    <View style={{ flexGrow: grow, flexBasis: 0, minWidth, padding: 12, gap: 4, borderRadius: 12, backgroundColor: colors.bgGroup }} testID={testID}>
      <Text variant="muted" numberOfLines={1}>{label}</Text>
      <Text variant={strong ? 'strong' : 'heading'} numberOfLines={strong ? 2 : 1} testID={`${testID}-Value`}>{value}</Text>
    </View>
  );
}
