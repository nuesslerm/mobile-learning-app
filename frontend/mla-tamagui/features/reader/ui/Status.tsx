import { PlacedText } from '@lib/skin/ui';
import { Pressable, StyleSheet } from 'react-native';

import type { Session } from './useWorkspace';

export function StatusButton({ id, label, press }: { id: string; label: string; press: () => void }) {
  return (
    <Pressable
      testID={id}
      accessibilityRole="button"
      accessibilityLabel={label}
      onPress={press}
      style={styles.status}
    >
      <PlacedText style={styles.label}>{label}</PlacedText>
    </Pressable>
  );
}

const stages = {
  saving: 'Saving…',
  sending: 'Sending…',
  transcribing: 'Transcribing…',
  offline: 'Saved offline',
  retry: 'Could not send · Retry',
};

export function Sending({ session }: { session: Session }) {
  const { delivery, message } = session;
  if (!delivery && !message) return null;
  return (
    <StatusButton
      id="ReaderDelivery"
      label={delivery ? stages[delivery] : message}
      press={delivery === 'retry' ? session.retryDelivery : session.dismissMessage}
    />
  );
}

const styles = StyleSheet.create({
  status: {
    position: 'absolute',
    bottom: 22,
    left: 52,
    backgroundColor: '#243245',
    minHeight: 44,
    borderRadius: 20,
    paddingHorizontal: 14,
    justifyContent: 'center',
  },
  label: { color: '#ffd390', fontSize: 15, lineHeight: 20, fontWeight: '500' },
});
