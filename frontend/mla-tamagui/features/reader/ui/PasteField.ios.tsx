import { PlacedText } from '@lib/skin/ui';
import { ClipboardPasteButton } from 'expo-clipboard';
import { StyleSheet, View } from 'react-native';
import type { PasteProps } from './PasteField';

export function PasteField({ id, label, paste }: PasteProps) {
  return (
    <View testID={id} style={styles.row}>
      <PlacedText style={styles.text}>{label.replace(/^Paste /, '')}</PlacedText>
      <ClipboardPasteButton
        style={styles.button}
        acceptedContentTypes={['plain-text']}
        backgroundColor="#31475b"
        foregroundColor="#e9f9ff"
        onPress={(event) => {
          if (event.type === 'text') paste(event.text);
        }}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: 6, paddingLeft: 10 },
  text: { flex: 1, color: '#eef3fa', fontSize: 14 },
  button: { width: 106, height: 44 },
});
