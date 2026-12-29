import { Icon, PlacedText } from '@lib/skin/ui';
import { Pressable, ScrollView, StyleSheet, View } from 'react-native';

import type { Approach } from '../domain/answer';

type Props = {
  alternatives: readonly Approach[];
  current?: string;
  select: (id?: string) => void;
};

export function History({ alternatives, current, select }: Props) {
  const options = [{ id: undefined, title: 'Original' }, ...alternatives];
  return (
    <ScrollView testID="ReaderHistoryPane" style={styles.pane} contentContainerStyle={styles.list}>
      {options.map(({ id, title }) => (
        <View key={id ?? 'base'} style={id ? styles.branch : undefined}>
          <Pressable testID={`ReaderApproach-${id ?? 'base'}`} accessibilityRole="button"
            accessibilityState={{ selected: current === id }} onPress={() => select(id)}
            style={[styles.option, current === id && styles.selected]}>
            <PlacedText style={styles.title}>{title}</PlacedText>
            {current === id && <Icon name="check" size={18} color="#84e6d1" />}
          </Pressable>
        </View>
      ))}
    </ScrollView>
  );
}

const styles = StyleSheet.create({
  pane: { position: 'absolute', top: 0, bottom: 0, right: 0, width: '50%', backgroundColor: '#101520' },
  list: { padding: 10, paddingBottom: 78 },
  option: { flexDirection: 'row', alignItems: 'center', minHeight: 48, padding: 10, gap: 8, borderRadius: 10 },
  selected: { backgroundColor: '#213f49' },
  branch: { marginLeft: 18, borderLeftWidth: 1, borderLeftColor: '#435065', paddingLeft: 8 },
  title: { color: '#edf3fe', flexShrink: 1, fontSize: 15, lineHeight: 20 },
});
