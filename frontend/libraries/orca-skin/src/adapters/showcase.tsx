import { StyleSheet, Text, View } from 'react-native';

import { useChatPalette } from './chatPalette';

// Orca has no showcase of its own: the skin gallery draws every entry of the contract under it.
function NoShowcase({ testID }: { testID: string }) {
  const colors = useChatPalette();
  return (
    <View testID={testID} style={[styles.page, { backgroundColor: colors.bgBase }]}>
      <Text style={[styles.text, { color: colors.textSecondary }]}>This design has no showcase. The skin gallery shows every component under it.</Text>
    </View>
  );
}

export const Showcase = () => <NoShowcase testID="ShowcaseScreen" />;
export const ChartsSpike = () => <NoShowcase testID="ChartsSpikeScreen" />;

const styles = StyleSheet.create({
  page: { flex: 1, alignItems: 'center', justifyContent: 'center', padding: 24 },
  text: { fontSize: 15, lineHeight: 20, textAlign: 'center' },
});
