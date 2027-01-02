import { PlacedText } from '@lib/skin/ui';
import { Pressable, StyleSheet } from 'react-native';

export type PasteProps = { id: string; label: string; paste: (text?: string) => void };

export function PasteField({ id, label, paste }: PasteProps) {
  return (
    <Pressable testID={id} accessibilityRole="button" onPress={() => paste()} style={styles.row}>
      <PlacedText style={styles.text}>{label}</PlacedText>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: { borderRadius: 13, minHeight: 44, backgroundColor: '#ffffff0d', justifyContent: 'center', paddingHorizontal: 12 },
  text: { color: '#eef3fa', fontSize: 14 },
});
